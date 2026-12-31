//! Katakana furigana norm (uwuwu#1783, owner 29.11.2026): every reading a
//! consumer receives is katakana, whatever script its source stored.
//!
//! The question and span surfaces are pinned by `furigana_tokens_regression`;
//! this file covers the grammar surface, which has no other public-API test.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::HashSet;
use std::sync::Mutex;

use origa::domain::{
    AnnotatedSpan, PrecomputedEntry, furiganize_text_precomputed, install_precomputed_entry,
    reset_precomputed_store,
};

// The precomputed store is process-global; each integration test binary is
// its own process, so this lock only serializes the tests in this file.
static STORE_LOCK: Mutex<()> = Mutex::new(());

struct StoreGuard;

impl Drop for StoreGuard {
    fn drop(&mut self) {
        reset_precomputed_store();
    }
}

/// Grammar examples read through the span-to-segment path. The source
/// reading stays as stored in JmdictFurigana; only the rendered
/// representation is katakana (owner 29.11, ADR-084 §2 tail).
#[test]
fn grammar_surface_span_reading_renders_katakana_ruby() {
    // Arrange
    let _lock = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _guard = StoreGuard;
    install_precomputed_entry(
        "平和",
        PrecomputedEntry {
            furigana_spans: vec![AnnotatedSpan {
                text: "平和".to_string(),
                reading: Some("へいわ".to_string()),
                reading_spans: vec![],
            }],
            tokens: vec![],
        },
    );

    // Act
    let html = furiganize_text_precomputed("平和", &HashSet::new())
        .expect("the entry carries a span reading");

    // Assert
    assert!(
        html.contains("<rt class=\"furigana-rt\">ヘイワ</rt>"),
        "grammar surface must render ヘイワ, got: {html}"
    );
}
