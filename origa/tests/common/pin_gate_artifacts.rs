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
fn artifact_base() -> PathBuf {
    let carrier = carrier_dir();
    let canonical_carrier = canonical_or_original(&carrier);
    let exe = std::env::current_exe().expect("test binary path");
    let canonical_exe = canonical_or_original(&exe);
    let relative = canonical_exe
        .strip_prefix(&canonical_carrier)
        .unwrap_or_else(|_| {
            panic!(
                "test binary {} is outside carrier {} — artifact dir cannot be derived; \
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
                "no build/deps component in {} — artifact dir cannot be derived",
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
            .and_then(|name| name.to_str())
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

pub(crate) fn find_corpus_binary(name: &str) -> CorpusBinary {
    let base = artifact_base();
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
             check CARGO_BUILD_BUILD_DIR / CARGO_TARGET_DIR / .cargo/config.toml",
            base.display()
        )
    })
}

/// Inputs are depfile right-hand sides; targets and `# env-dep:` trailers
/// are not inputs. Cargo writes relative inputs from the workspace root.
pub(crate) fn stale_inputs(binary: &CorpusBinary, workspace_root: &Path) -> Vec<StaleInput> {
    let source = fs::read_to_string(&binary.depfile).unwrap_or_else(|error| {
        panic!(
            "depfile {} is unreadable ({error}) — freshness cannot be checked",
            binary.depfile.display()
        )
    });
    let joined = source.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut stale: Vec<StaleInput> = Vec::new();
    for line in joined.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((_, inputs)) = line.split_once(": ") else {
            continue;
        };
        for token in inputs.split_whitespace() {
            let raw = PathBuf::from(token);
            let path = if raw.is_absolute() {
                raw
            } else {
                workspace_root.join(raw)
            };
            let modified = fs::metadata(&path).and_then(|meta| meta.modified()).ok();
            if (modified.is_none() || modified.is_some_and(|time| time > binary.modified))
                && !stale.iter().any(|entry| entry.path == path)
            {
                stale.push(StaleInput { path, modified });
            }
        }
    }
    stale
}

#[cfg(test)]
mod filename_predicate_tests {
    use super::is_executable_file;
    use std::path::Path;

    #[test]
    fn accepts_extensionless_and_exe_rejects_depfiles() {
        assert!(is_executable_file(Path::new("suite-hash")));
        assert!(is_executable_file(Path::new("suite-hash.exe")));
        assert!(!is_executable_file(Path::new("suite-hash.d")));
        assert!(!is_executable_file(Path::new("suite-hash.pdb")));
    }
}
