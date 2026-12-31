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
//! Two checks, because a text-only pin misses a broken delivery: this test
//! binary is itself a cargo child, so `std::env::var` observes the very same
//! `[env]` path the runner uses; the file check then pins `force = true`,
//! which no child-process observation can distinguish on an unhostile shell.
//! Dropping the key, lowering it to 20, or dropping `force` makes the suite
//! cut off again on a slow runner. Run:
//! `cargo test -p origa_ui --test wasm_test_budget_guard`.

#![cfg(not(target_arch = "wasm32"))]
// reads repo files; wasm-pack compiles this suite too
// reads repo files; wasm-pack compiles this suite too

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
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

/// A line trimmed of surrounding whitespace and of a trailing TOML comment.
/// `[env] # runtime budgets` is the same header as `[env]`, and a comment
/// after a value is not part of that value.
fn without_comment(line: &str) -> &str {
    let before_comment = line.split_once('#').map_or(line, |(before, _)| before);
    before_comment.trim()
}

/// Normalized inline table for the budget key from either valid carrier:
/// `[env]` with `WASM_BINDGEN_TEST_TIMEOUT = { ... }`, or the equivalent
/// `[env.WASM_BINDGEN_TEST_TIMEOUT]` subtable whose fields sit on separate
/// lines. Returns `None` only when no carrier for the key exists.
fn budget_table(source: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().map(without_comment).collect();
    for (i, line) in lines.iter().enumerate() {
        match *line {
            "[env]" => {
                for body in lines.iter().skip(i + 1).take_while(|l| !l.starts_with('[')) {
                    if let Some((key, value)) = body.split_once('=') {
                        if key.trim() == "WASM_BINDGEN_TEST_TIMEOUT" {
                            return Some(value.trim().to_string());
                        }
                    }
                }
            },
            "[env.WASM_BINDGEN_TEST_TIMEOUT]" => {
                let fields: Vec<&str> = lines
                    .iter()
                    .skip(i + 1)
                    .take_while(|l| !l.starts_with('['))
                    .filter(|l| !l.is_empty())
                    .copied()
                    .collect();
                return Some(format!("{{ {} }}", fields.join(", ")));
            },
            _ => {},
        }
    }
    None
}

/// Value of a named field inside an inline TOML table such as
/// `{ value = "180", force = true }`. Both quote styles are stripped.
fn inline_field<'a>(table: &'a str, field: &str) -> Option<&'a str> {
    let needle = format!("{field} = ");
    let start = table.find(&needle)? + needle.len();
    let rest = &table[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim().trim_matches(&['"', '\''][..]))
}

#[test]
fn cargo_hands_the_180_second_budget_to_the_test_binary() {
    // Act + Assert: cargo starts this binary as a child, so the value it
    // receives is delivered along the same [env] path as the test runner's.
    assert_eq!(
        std::env::var("WASM_BINDGEN_TEST_TIMEOUT").as_deref(),
        Ok("180"),
        "cargo did not deliver the 180 s budget to this binary. Cargo resolves \
         .cargo/config.toml from the working directory, so a launch outside the \
         workspace (--manifest-path from another cwd) or a --config override \
         leaves the runner at its 20 s default and the suite is cut off again"
    );
}

#[test]
fn wasm_runner_budget_carrier_keeps_value_and_force() {
    // Arrange
    let path = workspace_root().join(".cargo/config.toml");
    let source =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

    // Act
    let table = budget_table(&source).unwrap_or_else(|| {
        panic!(
            "no WASM_BINDGEN_TEST_TIMEOUT carrier in {} — cargo hands no budget \
             to child processes and the runner falls back to 20 s",
            path.display()
        )
    });

    // Assert
    assert_eq!(
        inline_field(&table, "value"),
        Some("180"),
        "the runner budget in {} must stay at 180 s (a lower value restores the \
         budget-class red job; no test or build fails when this key drifts)",
        path.display()
    );
    assert_eq!(
        inline_field(&table, "force"),
        Some("true"),
        "`force = true` in {} must stay: without it a stray shell \
         WASM_BINDGEN_TEST_TIMEOUT overrides the budget and the 20 s default returns",
        path.display()
    );
}
