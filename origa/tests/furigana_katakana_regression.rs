//! Katakana furigana norm (uwuwu#1783, owner 29.11.2026): every reading a
//! consumer receives is katakana, whatever script its source stored.
//!
//! These drive the public domain boundary so a future refactor of the
//! internal annotate paths cannot silently bring hiragana back to a screen.

use std::collections::HashSet;
use std::sync::Mutex;

use origa::dictionary::furigana_dict::ReadingSpan;
use origa::domain::{
    AnnotatedSpan, PartOfSpeech, PrecomputedEntry, PrecomputedToken, furiganize_segments,
    furiganize_segments_from_precomputed_tokens, furiganize_text_precomputed,
    install_precomputed_entry, reset_precomputed_store,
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

fn token(surface: &str, reading: &str) -> PrecomputedToken {
    PrecomputedToken {
        surface: surface.to_string(),
        base: surface.to_string(),
        reading: reading.to_string(),
        pos: PartOfSpeech::PreNounAdjectival,
    }
}

/// The phrase question surface: tokens already store ヒドク, spans store
/// the conflicting JmdictFurigana lemma むご (ADR-090, uwuwu#1705).
fn phrase_entry() -> PrecomputedEntry {
    PrecomputedEntry {
        furigana_spans: vec![AnnotatedSpan {
            text: "酷く".to_string(),
            reading: Some("むごい".to_string()),
            reading_spans: vec![ReadingSpan {
                start_index: 0,
                end_index: 0,
                text: "むご".to_string(),
            }],
        }],
        tokens: vec![
            token("酷く", "ヒドク"),
            token("ない", "ナイ"),
            token("！", "！"),
        ],
    }
}

#[test]
fn question_surface_token_reading_is_katakana() {
    let _lock = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _guard = StoreGuard;
    install_precomputed_entry("酷くない！", phrase_entry());

    let segments = furiganize_segments_from_precomputed_tokens("酷くない！", &HashSet::new())
        .expect("the phrase entry carries tokens");
    let reading = segments[0].reading();

    assert_eq!(
        reading,
        Some("ヒドク"),
        "the question surface must render the contextual token reading in katakana"
    );
}

#[test]
fn spans_surface_reading_is_katakana() {
    let _lock = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _guard = StoreGuard;
    install_precomputed_entry("酷くない！", phrase_entry());

    let segments = furiganize_segments("酷くない！", &HashSet::new())
        .expect("spans are present for the general path");

    assert_eq!(
        segments[0].reading(),
        Some("ムゴ"),
        "a span reading stored as hiragana must reach the consumer in katakana"
    );
}

/// Grammar examples read through the same span-to-segment path. The
/// source reading stays as stored in JmdictFurigana; only the rendered
/// representation is katakana (owner 29.11, ADR-084 §2 tail).
#[test]
fn grammar_surface_span_reading_renders_katakana_ruby() {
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

    let html = furiganize_text_precomputed("平和", &HashSet::new())
        .expect("the entry carries a span reading");

    assert!(
        html.contains("<rt class=\"furigana-rt\">ヘイワ</rt>"),
        "grammar surface must render ヘイワ, got: {html}"
    );
}
