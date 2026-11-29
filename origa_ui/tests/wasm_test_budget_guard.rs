//! Runner-budget guard for the WASM component tests (uwuwu#1762).
//!
//! `wasm-bindgen-test-runner` waits at most `WASM_BINDGEN_TEST_TIMEOUT`
//! seconds for the page's `test result:` line; the toolchain default (20 s
//! in wasm-bindgen 0.2.114) cut a full suite short on a slower runner,
//! turning the `wasm-test` CI job red with no failed assertion at all.
//! The budget now lives in one place: the root `.cargo/config.toml` `[env]`
//! section, with `force = true` so a stray shell value cannot restore the
//! 20 s default. Cargo spawns the runner through
//! `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER`, so it inherits `[env]`.
//!
//! Dropping the key, lowering it back to 20, or dropping `force` does not
//! break compilation or any ordinary test — every run just gets cut off
//! again on a slow runner. This pin fails loudly instead. Values are
//! compared strictly: the exact key, the exact value, and the exact
//! `force` flag. Run: `cargo test -p origa_ui --test wasm_test_budget_guard`.

#![cfg(not(target_arch = "wasm32"))] // reads repo files; wasm-pack compiles this suite too

use std::fs;
use std::path::{Path, PathBuf};

/// Workspace root: the parent of this crate's directory (origa_ui sits
/// directly under it). Fails loudly if the layout ever changes instead of
/// silently scanning nothing.
fn workspace_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("origa_ui has a parent")
        .to_path_buf();
    assert!(
        root.join("Cargo.toml").is_file(),
        "workspace root with Cargo.toml not found from {}",
        env!("CARGO_MANIFEST_DIR")
    );
    root
}

/// Body of a `[section]` in a TOML file: trimmed non-comment, non-blank
/// lines until the next section header. `None` when the header is absent.
fn section_lines(source: &str, header: &str) -> Option<Vec<String>> {
    let mut lines = source.lines();
    if !lines.by_ref().any(|line| line.trim() == header) {
        return None;
    }
    let mut body = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            break;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        body.push(trimmed.to_string());
    }
    Some(body)
}

/// Value of a named field inside an inline TOML table such as
/// `{ value = "180", force = true }`. Quotes are stripped so a string field
/// and a boolean field are compared the same way.
fn inline_field<'a>(table: &'a str, field: &str) -> Option<&'a str> {
    let needle = format!("{field} = ");
    let start = table.find(&needle)? + needle.len();
    let rest = &table[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim().trim_matches('"'))
}

#[test]
fn wasm_runner_budget_is_pinned_at_180_seconds_with_force() {
    // Arrange
    let path = workspace_root().join(".cargo/config.toml");
    let source =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

    // Act
    let env_section = section_lines(&source, "[env]").unwrap_or_else(|| {
        panic!(
            "{} has no [env] section — the WASM runner budget is no longer \
             delivered by cargo, so the toolchain's 20 s default returns",
            path.display()
        )
    });
    let entry = env_section
        .iter()
        .find(|line| {
            line.split_once('=')
                .is_some_and(|(key, _)| key.trim() == "WASM_BINDGEN_TEST_TIMEOUT")
        })
        .unwrap_or_else(|| {
            panic!(
                "WASM_BINDGEN_TEST_TIMEOUT is gone from [env] in {} — a full \
                 WASM suite will be cut off at the 20 s toolchain default again",
                path.display()
            )
        });
    let table = entry.split_once('=').map(|(_, value)| value).unwrap();

    // Assert
    assert_eq!(
        inline_field(table, "value"),
        Some("180"),
        "the runner budget in {} must stay at 180 s (a lower value restores the \
         budget-class red job; no test or build fails when this key drifts)",
        path.display()
    );
    assert_eq!(
        inline_field(table, "force"),
        Some("true"),
        "`force = true` in {} must stay: without it a stray shell \
         WASM_BINDGEN_TEST_TIMEOUT silently restores the 20 s default",
        path.display()
    );
}
