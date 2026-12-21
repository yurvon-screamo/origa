//! Corpus guard for uwuwu#2865: every surface in
//! `VERIFIED_COMMON_WORD_SURFACES` must be attested in the corpus as the
//! ordinary word its listing claims — at least one example or phrase
//! sentence tokenizes on the production path into a token with that exact
//! surface, an openable popup, and a non-empty translation. A listed
//! surface that never materializes (typo, corpus drift) fails here instead
//! of silently claiming class coverage in `token_has_popup`.

#[path = "translation_smoke/bootstrap.rs"]
mod bootstrap;

use std::collections::HashMap;

use serde::Deserialize;

use bootstrap::{cdn_path, ensure_all_dictionaries};
use origa::domain::{
    NativeLanguage, VERIFIED_COMMON_WORD_SURFACES, lookup_tokens_translations, token_has_popup,
    tokenize_text,
};

#[derive(Deserialize)]
struct ExampleRow {
    i: i64,
    x: String,
}

#[derive(Deserialize)]
struct TextRow {
    x: String,
}

fn example_sentences_by_id() -> HashMap<i64, String> {
    let dir = cdn_path(&["examples", "data"]);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read examples data dir {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    let mut sentences: HashMap<i64, String> = HashMap::new();
    for name in &names {
        let path = dir.join(name);
        let body = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let rows: Vec<ExampleRow> =
            serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        for row in rows {
            sentences.insert(row.i, row.x);
        }
    }
    sentences
}

fn example_refs_for(surface: &str) -> Vec<i64> {
    let path = cdn_path(&["examples", "index.json"]);
    let body =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let index: serde_json::Value =
        serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
    index
        .get("words")
        .and_then(|w| w.get(surface))
        .and_then(|row| row.get("refs"))
        .and_then(|refs| refs.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get(0).and_then(|v| v.as_i64()))
                .collect()
        })
        .unwrap_or_default()
}

fn phrase_sentences_containing(surface: &str) -> Vec<String> {
    let dir = cdn_path(&["phrases", "data"]);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read phrases data dir {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    let mut sentences = Vec::new();
    for name in &names {
        let path = dir.join(name);
        let body = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let rows: Vec<TextRow> =
            serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        for row in rows {
            if row.x.contains(surface) {
                sentences.push(row.x);
            }
        }
    }
    sentences
}

fn proven_clickable(sentence: &str, surface: &str) -> bool {
    let Ok(tokens) = tokenize_text(sentence) else {
        return false;
    };
    let translated = lookup_tokens_translations(&tokens, &NativeLanguage::Russian, sentence);
    translated.iter().any(|t| {
        t.surface_form == surface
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
    let examples = example_sentences_by_id();

    // Act
    let mut failures: Vec<String> = Vec::new();
    for surface in VERIFIED_COMMON_WORD_SURFACES {
        let mut proven = false;
        for id in example_refs_for(surface) {
            if let Some(sentence) = examples.get(&id) {
                if proven_clickable(sentence, surface) {
                    proven = true;
                    break;
                }
            }
        }
        if !proven {
            for sentence in phrase_sentences_containing(surface) {
                if proven_clickable(&sentence, surface) {
                    proven = true;
                    break;
                }
            }
        }
        if !proven {
            failures.push((*surface).to_string());
        }
    }

    // Assert
    assert!(
        failures.is_empty(),
        "verified_common_words: {} listed surface(s) never tokenize into a clickable \
         token in examples or phrases: {}",
        failures.len(),
        failures.join(", ")
    );
}
