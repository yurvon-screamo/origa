//! Independent pins for the katakana furigana norm (uwuwu#1783, owner 29.11).
//!
//! The engineer's `furigana_katakana_regression` and `furigana_tokens_regression`
//! already pin the public span/token render paths with in-process fixtures;
//! only the lib test `grammar_and_fallback_readings_are_katakana` depends on
//! the local corpus and can silently skip without it. This file covers what
//! neither does: the constructor's contract for readings already stored in
//! katakana (no double conversion), voiced and small kana, the long-vowel
//! mark, mixed scripts, and a token reading stored in hiragana.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::HashSet;
use std::sync::Mutex;

use origa::domain::{
    FuriganaSegment, PartOfSpeech, PrecomputedEntry, PrecomputedToken,
    furiganize_segments_from_precomputed_tokens, install_precomputed_entry,
    reset_precomputed_store,
};
use rstest::rstest;

// The precomputed store is process-global; this binary is its own process,
// so the lock serializes only the tests in this file.
static STORE_LOCK: Mutex<()> = Mutex::new(());

struct StoreGuard;

impl Drop for StoreGuard {
    fn drop(&mut self) {
        reset_precomputed_store();
    }
}

/// Every reading source enters through `FuriganaSegment::new`. Hiragana from
/// any source becomes katakana; an already-katakana reading (the token path's
/// stored form) must survive unchanged, or a second conversion would corrupt
/// it. Mixed script and small voiced kana are part of the same contract.
#[rstest]
#[case::hiragana("たべもの", "タベモノ")]
#[case::katakana_is_a_noop("タベモノ", "タベモノ")]
#[case::voiced_and_small_kana("どりょく", "ドリョク")]
#[case::mixed_scripts("たベもの", "タベモノ")]
#[case::long_vowel_is_preserved("パー", "パー")]
fn segment_reading_is_katakana_and_idempotent(#[case] source: &str, #[case] expected: &str) {
    // Arrange
    let segment = FuriganaSegment::new("食べ物".to_string(), Some(source.to_string()), false);

    // Act
    let reading = segment.reading();

    // Assert
    assert_eq!(reading, Some(expected), "reading for source {source}");
}

/// The token path has no second converter of its own: even a token reading
/// stored in hiragana comes out katakana because the segment constructor is
/// the one entrance. Pins the single-rule design of ADR-084 §2.
#[test]
fn hiragana_token_reading_also_renders_katakana() {
    // Arrange
    let _lock = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _guard = StoreGuard;
    install_precomputed_entry(
        "酷くない！",
        PrecomputedEntry {
            furigana_spans: vec![],
            tokens: vec![
                PrecomputedToken {
                    surface: "酷く".to_string(),
                    base: "酷い".to_string(),
                    reading: "ひどく".to_string(),
                    pos: PartOfSpeech::PreNounAdjectival,
                },
                PrecomputedToken {
                    surface: "ない".to_string(),
                    base: "ない".to_string(),
                    reading: String::new(),
                    pos: PartOfSpeech::Particle,
                },
                PrecomputedToken {
                    surface: "！".to_string(),
                    base: "！".to_string(),
                    reading: String::new(),
                    pos: PartOfSpeech::Symbol,
                },
            ],
        },
    );

    // Act
    let segments = furiganize_segments_from_precomputed_tokens("酷くない！", &HashSet::new())
        .expect("the entry carries complete token coverage");

    // Assert
    assert_eq!(
        segments[0].reading(),
        Some("ヒドク"),
        "token reading must be normalized by the constructor"
    );
}
