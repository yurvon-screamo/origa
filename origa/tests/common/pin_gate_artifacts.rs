//! Artifact lookup for the grammar pin-gate e2e guard.
//!
//! Cargo 1.100 changed the layout: old `<carrier>/<profile>/deps/<target>-<hash>`,
//! new `<carrier>/<profile>/build/origa/<hash>/out/<target>-<hash>`. Both are
//! searched; a missing artifact fails loudly, never skips.
//!
//! Carrier: `CARGO_BUILD_BUILD_DIR`, else `CARGO_TARGET_DIR`, else workspace
//! `target/`. Relative values are out of contract (cargo resolves them from its
//! invocation cwd), as are `build.build-dir` and `[build] target-dir` from config.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[path = "pin_gate_depfile.rs"]
mod pin_gate_depfile;

pub(crate) struct CorpusBinary {
    pub(crate) path: PathBuf,
    pub(crate) depfile: PathBuf,
    pub(crate) modified: SystemTime,
}

pub(crate) struct StaleInput {
    pub(crate) path: PathBuf,
    pub(crate) modified: Option<SystemTime>,
}

pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("origa lives in the workspace")
        .to_path_buf()
}

fn carrier_dir() -> PathBuf {
    for var in ["CARGO_BUILD_BUILD_DIR", "CARGO_TARGET_DIR"] {
        if let Some(value) = std::env::var_os(var) {
            let path = PathBuf::from(value);
            assert!(
                path.is_absolute(),
                "{var} is relative ({}) — out of contract: cargo resolves it from its invocation cwd, \
                 which a test process cannot see; pass an absolute path",
                path.display()
            );
            return path;
        }
    }
    workspace_root().join("target")
}

/// Canonicalize when possible; otherwise keep the path for the caller's diagnostic.
fn canonical_or_original(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Profile directory of the current run, derived from the test binary's own
/// path: the ancestor before `build` (new layout) or `deps` (old layout).
/// This also handles nested target dirs (coverage uses
/// `target/llvm-cov-target/`) and `--target <triple>` dirs.
fn profile_dir() -> PathBuf {
    let carrier = carrier_dir();
    let canonical_carrier = canonical_or_original(&carrier);
    let exe = std::env::current_exe().expect("test binary path");
    let canonical_exe = canonical_or_original(&exe);
    let relative = canonical_exe
        .strip_prefix(&canonical_carrier)
        .unwrap_or_else(|_| {
            panic!(
                "test binary {} is outside carrier {} — profile dir cannot be derived; \
             check CARGO_BUILD_BUILD_DIR / CARGO_TARGET_DIR / .cargo/config.toml \
             (build.build-dir, [build] target-dir) and relative values",
                canonical_exe.display(),
                canonical_carrier.display()
            )
        });
    let components: Vec<_> = relative.components().collect();
    let anchor = components
        .iter()
        .rposition(|c| c.as_os_str() == "build" || c.as_os_str() == "deps")
        .unwrap_or_else(|| {
            panic!(
                "no build/deps component in {} — profile dir cannot be derived",
                canonical_exe.display()
            )
        });
    canonical_carrier.join(components[..anchor].iter().collect::<PathBuf>())
}

/// Cargo appends `.exe` to executables on Windows; `.d` depfiles and `.pdb`
/// debug files share the directory and must not be spawned.
pub(crate) fn is_executable_file(path: &Path) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        None | Some("exe") => true,
        Some(_) => false,
    }
}

fn scan_dir(dir: &Path, name: &str, best: &mut Option<CorpusBinary>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let prefix = format!("{name}-");
    for entry in entries.flatten() {
        let path = entry.path();
        let is_match = path
            .file_name()
            .and_then(|file_name| file_name.to_str())
            .is_some_and(|file_name| file_name.starts_with(&prefix));
        if !is_match || !path.is_file() || !is_executable_file(&path) {
            continue;
        }
        let Ok(modified) = path.metadata().and_then(|meta| meta.modified()) else {
            continue;
        };
        let is_newer = best
            .as_ref()
            .is_none_or(|current| modified > current.modified);
        if is_newer {
            *best = Some(CorpusBinary {
                depfile: path.with_extension("d"),
                path,
                modified,
            });
        }
    }
}

/// Binary lookup for the corpus guard: the shared `<profile>/deps/` tree
/// (the older cargo layout, common to all packages) and the package-scoped
/// `build/origa` branch. Only the eight `origa` binaries named in the guard
/// are covered. The three `utils` corpus consumers
/// (`word_identity_table_contract`, `grammar_precompute_readings`,
/// `precompute_skip`) are outside by that scope decision, not because they
/// are protected — their suites have no unit tests for the gate wiring, so
/// a removed `corpus_available` call there goes green. Covering one needs
/// BOTH this lookup and the guard's explicit case list extended.
pub(crate) fn find_corpus_binary(name: &str) -> CorpusBinary {
    let base = profile_dir();
    let mut best = None;
    scan_dir(&base.join("deps"), name, &mut best);
    let builds = base.join("build").join("origa");
    if let Ok(entries) = fs::read_dir(&builds) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                scan_dir(&entry.path().join("out"), name, &mut best);
            }
        }
    }
    best.unwrap_or_else(|| {
        panic!(
            "corpus binary `{name}` not found under {} — searched \
             `<carrier>/<profile>/deps/{name}-<hash>` (old layout) and \
             `<carrier>/<profile>/build/origa/<hash>/out/{name}-<hash>` (new layout); \
             build the corpus suites first with `cargo test -p origa` (full suite), then \
             check CARGO_BUILD_BUILD_DIR / CARGO_TARGET_DIR / .cargo/config.toml",
            base.display()
        )
    })
}

/// Inputs are depfile right-hand sides; targets and `# env-dep:` trailers
/// are not inputs. Cargo writes relative inputs from the workspace root.
pub(crate) fn stale_inputs(binary: &CorpusBinary, workspace: &Path) -> Vec<StaleInput> {
    let source = fs::read_to_string(&binary.depfile).unwrap_or_else(|error| {
        panic!(
            "depfile {} is unreadable ({error}) — freshness cannot be checked",
            binary.depfile.display()
        )
    });
    let context = format!(
        "binary {} depfile {}",
        binary.path.display(),
        binary.depfile.display()
    );
    let mut stale: Vec<StaleInput> = Vec::new();
    for path in pin_gate_depfile::require_inputs(&source, workspace, &context) {
        let modified = fs::metadata(&path).and_then(|meta| meta.modified()).ok();
        if modified.is_none() || modified.is_some_and(|time| time > binary.modified) {
            stale.push(StaleInput { path, modified });
        }
    }
    stale
}

#[cfg(test)]
mod filename_predicate_tests {
    use super::is_executable_file;
    use rstest::rstest;
    use std::path::Path;

    #[rstest]
    #[case::extensionless("suite-hash", true)]
    #[case::windows_exe("suite-hash.exe", true)]
    #[case::depfile("suite-hash.d", false)]
    #[case::pdb("suite-hash.pdb", false)]
    fn executable_file_filter_classifies_artifact_names(
        #[case] name: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(is_executable_file(Path::new(name)), expected);
    }
}
