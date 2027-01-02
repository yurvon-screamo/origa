//! Guard for synchronous `platform_name()` readers in wasm tests (uwuwu#3238).
//!
//! `platform_name()` reads `navigator.userAgent` synchronously, and
//! parallel async tests in the same wasm group hold a
//! `UserAgentOverride` and a `TauriMock` across `.await` points. A
//! synchronous test that reads the platform after an `.await` can
//! therefore observe another test's override and flake depending on
//! poll order (the #3216 class). The one legitimate reader compares
//! against `platform_name()` read in the same synchronous block that
//! follows the effect flush (`tick().await`), with no `.await`
//! between capture and comparison.
//!
//! Pins: exactly one code occurrence of `platform_name()` across all
//! `*_wasm_tests.rs` files, in `analytics_identity_wasm_tests.rs`, and
//! the nearest preceding `.await` line is the `tick().await;` flush.

#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

fn wasm_test_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            wasm_test_files(&path, out);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("_wasm_tests.rs"))
        {
            out.push(path);
        }
    }
}

/// Code occurrences of `platform_name()` (comment lines excluded).
fn platform_reads(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let code = line.trim_start();
            if code.starts_with("//") {
                None
            } else if code.match_indices("platform_name()").any(|(at, _)| {
                matches!(
                    code[at + "platform_name()".len()..].chars().next(),
                    Some(',' | ')')
                )
            }) {
                // A call, not a mention inside a string literal: the
                // character after `platform_name()` ends the call.
                Some(i)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn only_one_synchronous_platform_reader_and_it_reads_in_the_flush_block() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    wasm_test_files(&src, &mut files);
    assert!(
        !files.is_empty(),
        "no *_wasm_tests.rs files found under src/"
    );

    let mut total = 0usize;
    let mut reader_file: Option<PathBuf> = None;
    for file in &files {
        let text =
            fs::read_to_string(file).unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        let reads = platform_reads(&text);
        total += reads.len();
        if !reads.is_empty() {
            assert!(
                reader_file.is_none(),
                "platform_name() is read synchronously in more than one wasm \
                 test file: {:?} and {:?}",
                reader_file.as_ref().unwrap(),
                file
            );
            reader_file = Some(file.clone());
        }
    }
    assert_eq!(
        total, 1,
        "expected exactly one synchronous platform_name() reader in wasm \
         tests, found {total}"
    );

    let reader = reader_file.expect("one reader file");
    assert_eq!(
        reader.file_name().and_then(|n| n.to_str()),
        Some("analytics_identity_wasm_tests.rs"),
        "the synchronous platform reader must stay in \
         analytics_identity_wasm_tests.rs, got {}",
        reader.display()
    );

    let text =
        fs::read_to_string(&reader).unwrap_or_else(|e| panic!("read {}: {e}", reader.display()));
    let lines: Vec<&str> = text.lines().collect();
    let read_line = platform_reads(&text)[0];
    let await_line = lines[..read_line]
        .iter()
        .rposition(|l| l.contains(".await"))
        .unwrap_or_else(|| panic!("no .await precedes the platform read"));
    assert_eq!(
        lines[await_line].trim(),
        "tick().await;",
        "the platform read must follow the tick().await flush with no \
         other .await in between; nearest await line is: {}",
        lines[await_line].trim()
    );
}
