//! Pin for the `origa/build.rs` corpus resolver (uwuwu#2570 review): the
//! build script cannot import the crate, so it includes
//! `origa/build_corpus.rs` verbatim — this suite includes the same file,
//! so a regression in the build-mirror logic (empty HOME masking a set
//! USERPROFILE) reddens CI instead of passing silently.

// The included file carries its own `use` items (OsStr, PathBuf).
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
include!("../build_corpus.rs");

fn resolve(explicit: Option<&str>, home: Option<&str>, userprofile: Option<&str>) -> PathBuf {
    resolve_corpus_dir(
        explicit.map(OsStr::new),
        home.map(OsStr::new),
        userprofile.map(OsStr::new),
    )
}

#[test]
fn explicit_env_override_wins_over_home() {
    assert_eq!(
        resolve(Some("/data/origa-cdn"), Some("/home/tester"), None),
        PathBuf::from("/data/origa-cdn")
    );
}

#[test]
fn empty_home_falls_through_to_userprofile() {
    assert_eq!(
        resolve(None, Some(""), Some("C:\\Users\\tester")),
        PathBuf::from("C:\\Users\\tester").join("origa-cdn")
    );
}

#[test]
fn empty_home_and_empty_userprofile_fall_back_to_a_relative_path() {
    assert_eq!(
        resolve(None, Some(""), Some("")),
        PathBuf::from("origa-cdn")
    );
}

#[test]
fn missing_home_falls_back_to_a_relative_path() {
    assert_eq!(resolve(None, None, None), PathBuf::from("origa-cdn"));
}

#[test]
fn home_is_the_default_location() {
    assert_eq!(
        resolve(None, Some("/home/tester"), Some("C:\\Users\\tester")),
        PathBuf::from("/home/tester").join("origa-cdn")
    );
}

/// Names of env vars read via `var_os("…")` in `origa/build.rs`. The pin
/// derives its checked set from this data instead of holding a copy of the
/// resolver's variable list, so a fourth resolver input without a directive
/// reddens by itself. The anchor assertion keeps the derivation honest: an
/// empty or drifted scan cannot pass vacuously.
fn build_script_read_vars(source: &str) -> std::collections::BTreeSet<String> {
    let mut vars = std::collections::BTreeSet::new();
    let mut rest = source;
    while let Some(start) = rest.find("var_os(\"") {
        let tail = &rest[start + "var_os(\"".len()..];
        let Some(end) = tail.find('"') else { break };
        vars.insert(tail[..end].to_string());
        rest = &tail[end..];
    }
    vars
}

/// Every env var the corpus resolver in `origa/build.rs` reads must have a
/// matching `cargo:rerun-if-env-changed` directive printed by `main`
/// (uwuwu#2729). The scan proves the literal directive line exists in
/// `main`; actual emission on an env change is covered by the live
/// `cargo build` probe (changing `HOME` with `ORIGA_CDN_DIR` unset must
/// rerun the script and rewrite the watched manifest path).
#[test]
fn every_resolver_env_var_declares_a_rerun_watch() {
    // Arrange
    let source =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build.rs"))
            .expect("origa/build.rs must be readable");
    let read_vars = build_script_read_vars(&source);

    // Assert: the anchor proves the scan saw the resolver's real inputs.
    for expected in ["ORIGA_CDN_DIR", "HOME", "USERPROFILE"] {
        assert!(
            read_vars.contains(expected),
            "build.rs no longer reads {expected} (scan found {read_vars:?}) — \
             update the resolver mirror and this anchor together"
        );
    }
    for var in &read_vars {
        let directive = format!("println!(\"cargo:rerun-if-env-changed={var}\");");
        assert!(
            source.contains(&directive),
            "origa/build.rs reads {var} but never prints `{directive}` — a change \
             to {var} would not rerun the build script and the corpus path \
             would stay stale until the next watched-file change"
        );
    }
}
