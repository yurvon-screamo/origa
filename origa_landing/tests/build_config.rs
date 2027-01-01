//! Prove-It and drift-detection tests for `origa_landing/build_config.rs`.
//!
//! `#[path]`-includes the pure `build_config` module and exercises
//! `resolve_env` across the three input shapes (unset / empty / set). The
//! unset case asserts the literal canonical landing host, so it doubles as a
//! drift guard for `DEFAULT_LANDING` (a revert to the stale `origa.app`
//! breaks it).

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "../build_config.rs"]
mod build_config;

use build_config::{DEFAULT_LANDING, resolve_env};

#[test]
fn resolve_env_uses_default_when_unset() {
    assert_eq!(resolve_env(None, DEFAULT_LANDING), "https://origa.jp");
}

/// The empty-shell-var bug case: a var SET to `""` must still fall back to the
/// default. A naive `unwrap_or_else` would return `""` here (it only catches
/// the `Err` of an unset var), producing relative canonical/OG/JSON-LD URLs.
#[test]
fn resolve_env_uses_default_when_empty() {
    assert_eq!(resolve_env(Some(""), DEFAULT_LANDING), "https://origa.jp");
}

#[test]
fn resolve_env_uses_explicit_value_when_set() {
    assert_eq!(
        resolve_env(Some("https://staging.example.com"), DEFAULT_LANDING),
        "https://staging.example.com"
    );
}

/// Names of env vars read via `var("…")` in `origa_landing/build.rs`,
/// minus the cargo-set `CARGO_MANIFEST_DIR` (not user env; no directive
/// is owed for it). Deriving the checked set from the source keeps a new
/// env read from slipping in without its rerun watch.
fn build_script_read_vars(source: &str) -> std::collections::BTreeSet<String> {
    let mut vars = std::collections::BTreeSet::new();
    let mut rest = source;
    while let Some(start) = rest.find("var(\"") {
        let tail = &rest[start + "var(\"".len()..];
        let Some(end) = tail.find('"') else { break };
        vars.insert(tail[..end].to_string());
        rest = &tail[end..];
    }
    vars.remove("CARGO_MANIFEST_DIR");
    vars
}

/// Every env var read by `origa_landing/build.rs` must have a matching
/// `cargo:rerun-if-env-changed` directive printed by `main` (uwuwu#2729).
/// The scan proves the literal directive line exists in `main`; actual
/// emission on an env change is covered by the live `cargo build` probe
/// (changing `ORIGA_APP_BASE_URL` with untouched files must rerun the
/// script and rewrite the emitted `rustc-env`).
#[test]
fn every_read_env_var_declares_a_rerun_watch() {
    // Arrange
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut source = std::fs::read_to_string(manifest_dir.join("build.rs"))
        .expect("origa_landing/build.rs must be readable");
    // The script is split into build/part_*.rs modules (uwuwu#3493); env
    // reads may live there, so the scan covers them too.
    let mut parts: Vec<_> = std::fs::read_dir(manifest_dir.join("build"))
        .expect("origa_landing/build/ must be readable")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    parts.sort();
    for part in parts {
        source.push_str(
            &std::fs::read_to_string(&part)
                .expect("build script part must be readable"),
        );
    }
    let read_vars = build_script_read_vars(&source);

    // Assert: the anchor proves the scan saw the script's real inputs.
    for expected in [
        "ORIGA_LANDING_BASE_URL",
        "ORIGA_APP_BASE_URL",
        "ORIGA_BUILD_DATE",
    ] {
        assert!(
            read_vars.contains(expected),
            "build.rs no longer reads {expected} (scan found {read_vars:?}) — \
             update the script and this anchor together"
        );
    }
    for var in &read_vars {
        let directive = format!("println!(\"cargo:rerun-if-env-changed={var}\");");
        assert!(
            source.contains(&directive),
            "origa_landing/build.rs reads {var} but never prints `{directive}` — \
             a change to {var} would not rerun the build script and a stale \
             value would stay baked in until the next watched-file change"
        );
    }
}

/// The Docker image bakes its own default of the landing origin
/// (`origa_landing/Dockerfile`, `ARG ORIGA_LANDING_BASE_URL`): it must agree
/// with `DEFAULT_LANDING`, otherwise a build without the build argument
/// ships another canonical host than a cargo build does.
#[test]
fn dockerfile_default_landing_matches_default_landing() {
    let dockerfile = include_str!("../Dockerfile");
    let expected = format!("ARG ORIGA_LANDING_BASE_URL={DEFAULT_LANDING}");
    assert!(
        dockerfile.contains(&expected),
        "Dockerfile must default ORIGA_LANDING_BASE_URL to {DEFAULT_LANDING}"
    );
}
