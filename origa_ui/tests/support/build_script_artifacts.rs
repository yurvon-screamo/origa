//! Build-script artifact lookup for the `origa_ui` directive guards.
//!
//! Cargo 1.100 changed the build-dir layout. The old form is
//! `<carrier>/<profile>/build/origa_ui-<hash>/output`; the new form is
//! `<carrier>/<profile>/build/origa_ui/<hash>/run/stdout`. Both are
//! searched. A missing output is a loud failure: a guard that skips when
//! it cannot find its input is the defect this module prevents.
//!
//! The carrier is `CARGO_BUILD_BUILD_DIR`, else `CARGO_TARGET_DIR`, else
//! the workspace `target/`. Relative values are out of contract (cargo
//! resolves them from its invocation cwd, invisible to a test process),
//! as are `build.build-dir` and `[build] target-dir` from config; every
//! unsupported carrier ends in a diagnostic, never a silent skip.
//! The profile comes from the test binary's path under the carrier, so
//! cross-compilation triple dirs and other profiles cannot outvote the
//! current host run.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("origa_ui lives in the workspace")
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

fn canonical_or_original(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn carrier_and_profile() -> (PathBuf, String) {
    let carrier = carrier_dir();
    let canonical_carrier = canonical_or_original(&carrier);
    let exe = std::env::current_exe().expect("test binary path");
    let canonical_exe = canonical_or_original(&exe);
    let relative = canonical_exe
        .strip_prefix(&canonical_carrier)
        .unwrap_or_else(|_| {
            panic!(
                "test binary {} is outside carrier {} — profile cannot be derived; \
             check CARGO_BUILD_BUILD_DIR / CARGO_TARGET_DIR / .cargo/config.toml \
             (build.build-dir, [build] target-dir) and relative values",
                canonical_exe.display(),
                canonical_carrier.display()
            )
        });
    let components: Vec<_> = relative.components().collect();
    let profile = components
        .first()
        .expect("binary path has a component")
        .as_os_str()
        .to_string_lossy()
        .into_owned();
    assert!(
        !(profile.contains('-')
            && components
                .get(1)
                .is_some_and(|c| c.as_os_str() == "debug" || c.as_os_str() == "release")),
        "path {relative:?} looks like `--target <triple>` — out of contract; \
         profile must be the first component under the carrier"
    );
    (canonical_carrier, profile)
}

fn consider(candidate: PathBuf, best: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(modified) = candidate.metadata().and_then(|meta| meta.modified()) else {
        return;
    };
    if best.as_ref().is_none_or(|(current, _)| modified > *current) {
        *best = Some((modified, candidate));
    }
}

fn scan_dir(dir: &Path, best: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with("origa_ui-") {
            consider(path.join("output"), best);
        } else if name == "origa_ui" {
            let Ok(runs) = fs::read_dir(&path) else {
                continue;
            };
            for run in runs.flatten() {
                if run.path().is_dir() {
                    consider(run.path().join("run/stdout"), best);
                }
            }
        }
    }
}

/// Freshest cached output of the `origa_ui` build script in the current
/// profile. Host-only by construction: triple dirs are a different first
/// component under the carrier and are never visited.
pub(crate) fn script_output() -> PathBuf {
    let (carrier, profile) = carrier_and_profile();
    let base = carrier.join(&profile).join("build");
    let mut best = None;
    scan_dir(&base, &mut best);
    best.map(|(_, path)| path).unwrap_or_else(|| {
        panic!(
            "origa_ui build script output not found under {} — searched \
             `<carrier>/<profile>/build/origa_ui-<hash>/output` (old layout) and \
             `<carrier>/<profile>/build/origa_ui/<hash>/run/stdout` (new layout); \
             check CARGO_BUILD_BUILD_DIR / CARGO_TARGET_DIR / .cargo/config.toml \
             (build.build-dir, [build] target-dir) and relative values",
            base.display()
        )
    })
}

pub(crate) fn script_output_content() -> String {
    let output = script_output();
    fs::read_to_string(&output).unwrap_or_else(|error| {
        panic!(
            "build script output {} is unreadable: {error}",
            output.display()
        )
    })
}
