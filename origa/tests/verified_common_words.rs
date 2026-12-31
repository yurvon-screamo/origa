//! Corpus guard for uwuwu#2865: every surface in
//! `VERIFIED_COMMON_WORD_SURFACES` must be attested in the corpus as the
//! ordinary word its listing claims — at least one example or phrase
//! sentence tokenizes on the production path into a `ProperNoun` token
//! with that exact surface (the mistagging this list exists for), an
//! openable popup, and a non-empty translation. A listed surface that
//! never materializes that way (typo, corpus drift, name-only usage)
//! fails here instead of silently claiming class coverage in
//! `token_has_popup`.
//!
//! Sampling mirrors the class scan: every examples row and every phrases
//! unit (full text plus each sentence from the domain splitter), filtered
//! by surface substring. The examples word index is not used — it does
//! not cover every sentence the production tokenizer emits the surface in.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "translation_smoke/bootstrap.rs"]
mod bootstrap;

use serde::Deserialize;

use bootstrap::{cdn_path, ensure_all_dictionaries};
use origa::domain::{
    NativeLanguage, PartOfSpeech, VERIFIED_COMMON_WORD_SURFACES, lookup_tokens_translations,
    split_japanese_sentences, token_has_popup, tokenize_text,
};

#[derive(Deserialize)]
struct ExampleRow {
    #[allow(dead_code)]
    i: i64,
    x: String,
}

#[derive(Deserialize)]
struct TextRow {
    x: String,
}

fn data_files(dir_name: &str) -> Vec<std::path::PathBuf> {
    let dir = cdn_path(&[dir_name, "data"]);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {dir_name} data dir {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    names.iter().map(|n| dir.join(n)).collect()
}

fn example_sentences() -> Vec<String> {
    let mut sentences = Vec::new();
    for path in data_files("examples") {
        let body = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let rows: Vec<ExampleRow> =
            serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        sentences.extend(rows.into_iter().map(|r| r.x));
    }
    sentences
}

/// Phrase units the production renderers tokenize: full text plus each
/// sentence from the domain splitter (same units as `popup_hole_scan`).
fn phrase_units() -> Vec<String> {
    let mut units = Vec::new();
    for path in data_files("phrases") {
        let body = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let rows: Vec<TextRow> =
            serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        for row in rows {
            units.push(row.x.clone());
            for sentence in split_japanese_sentences(&row.x) {
                if sentence != row.x {
                    units.push(sentence.to_string());
                }
            }
        }
    }
    units
}

fn proven_clickable_mistagged(sentence: &str, surface: &str) -> bool {
    let Ok(tokens) = tokenize_text(sentence) else {
        return false;
    };
    let translated = lookup_tokens_translations(&tokens, &NativeLanguage::Russian, sentence);
    translated.iter().any(|t| {
        t.surface_form == surface
            && t.pos == PartOfSpeech::ProperNoun
            && token_has_popup(t)
            && t.translation
                .as_deref()
                .is_some_and(|g| !g.trim().is_empty())
    })
}

#[test]
fn every_verified_common_word_surface_is_attested_clickable_in_corpus() {
    // Arrange
    if !ensure_all_dictionaries("verified_common_words") {
        return;
    }
    assert!(
        !VERIFIED_COMMON_WORD_SURFACES.is_empty(),
        "verified common word list must not be empty"
    );
    let examples = example_sentences();
    let phrases = phrase_units();

    // Act
    let mut failures: Vec<String> = Vec::new();
    for surface in VERIFIED_COMMON_WORD_SURFACES {
        let proven = examples
            .iter()
            .filter(|s| s.contains(surface))
            .any(|s| proven_clickable_mistagged(s, surface))
            || phrases
                .iter()
                .filter(|s| s.contains(surface))
                .any(|s| proven_clickable_mistagged(s, surface));
        if !proven {
            failures.push((*surface).to_string());
        }
    }

    // Assert
    assert!(
        failures.is_empty(),
        "verified_common_words: {} listed surface(s) never tokenize into a mistagged \
         clickable token in examples or phrases: {}",
        failures.len(),
        failures.join(", ")
    );
}
