//! Corpus guard for uwuwu#2865: every candidate word the `token-popup-add`
//! screenshot scenario clicks through must tokenize on the production path
//! into a clickable token — surface equal to the candidate, popup open,
//! vocabulary POS, non-empty translation — in at least one of its example
//! sentences from the corpus index. The candidate list is parsed from the
//! single literal in the scenario file, so the scenario and this guard can
//! never drift apart. A candidate that renders plain (e.g. an ordinary
//! word SudachiDict mistags as a proper noun) reddens here instead of
//! failing the capture with "token present".

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "translation_smoke/bootstrap.rs"]
mod bootstrap;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use bootstrap::{cdn_path, ensure_all_dictionaries};
use origa::domain::{
    NativeLanguage, TokenTranslation, lookup_tokens_translations, token_has_popup, tokenize_text,
};

#[derive(Deserialize)]
struct SentenceRow {
    i: i64,
    x: String,
}

const SCENARIO_ANCHOR: &str = "for (const candidate of [";

/// The scenario's candidate literal — exactly one anchor occurrence in
/// `end2end/shots/scenarios/token-popup-add.ts`; zero or several is a loud
/// failure, never a silent empty pass.
fn scenario_candidates() -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../end2end/shots/scenarios/token-popup-add.ts");
    let body = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read scenario {}: {e}", path.display()));
    let hits: Vec<usize> = body
        .match_indices(SCENARIO_ANCHOR)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "token_popup_candidates: expected exactly one `{SCENARIO_ANCHOR}` literal \
         in {}, found {}",
        path.display(),
        hits.len()
    );
    let tail = &body[hits[0] + SCENARIO_ANCHOR.len()..];
    let close = tail
        .find(']')
        .unwrap_or_else(|| panic!("candidate literal in {} is not closed", path.display()));
    let list = &tail[..close];
    let mut candidates = Vec::new();
    let mut rest = list;
    while let Some(open) = rest.find('"') {
        let after = &rest[open + 1..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated candidate string in {}", path.display()));
        candidates.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    assert!(
        !candidates.is_empty(),
        "token_popup_candidates: candidate literal in {} parsed to an empty list",
        path.display()
    );
    candidates
}

fn example_refs(index_path: &Path, candidates: &[String]) -> Vec<(String, Vec<i64>)> {
    let body = std::fs::read_to_string(index_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", index_path.display()));
    let index: serde_json::Value = serde_json::from_str(&body)
        .unwrap_or_else(|e| panic!("parse {}: {e}", index_path.display()));
    let words = index
        .get("words")
        .and_then(|w| w.as_object())
        .unwrap_or_else(|| panic!("examples index {} has no words map", index_path.display()));
    candidates
        .iter()
        .map(|candidate| {
            let refs: Vec<i64> = words
                .get(candidate)
                .and_then(|row| row.get("refs"))
                .and_then(|refs| refs.as_array())
                .unwrap_or_else(|| panic!("examples index has no refs for candidate {candidate}"))
                .iter()
                .filter_map(|r| r.get(0).and_then(|v| v.as_i64()))
                .collect();
            assert!(
                !refs.is_empty(),
                "token_popup_candidates: candidate {candidate} has no example refs in {}",
                index_path.display()
            );
            (candidate.clone(), refs)
        })
        .collect()
}

fn sentences_by_id(ids: &[i64]) -> HashMap<i64, String> {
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
        if ids.iter().all(|id| sentences.contains_key(id)) {
            break;
        }
        let path = dir.join(name);
        let body = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let rows: Vec<SentenceRow> =
            serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        for row in rows {
            if ids.contains(&row.i) {
                sentences.insert(row.i, row.x);
            }
        }
    }
    sentences
}

fn is_clickable_candidate_token(token: &TokenTranslation, candidate: &str) -> bool {
    token.surface_form == candidate
        && token.pos.is_vocabulary_word()
        && token_has_popup(token)
        && token
            .translation
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty())
}

#[test]
fn every_scenario_candidate_tokenizes_into_a_clickable_token() {
    // Arrange
    if !ensure_all_dictionaries("token_popup_candidates") {
        return;
    }
    let candidates = scenario_candidates();
    let refs = example_refs(&cdn_path(&["examples", "index.json"]), &candidates);
    let all_ids: Vec<i64> = refs
        .iter()
        .flat_map(|(_, ids)| ids.iter().copied())
        .collect();
    let sentences = sentences_by_id(&all_ids);

    // Act
    let mut failures: Vec<String> = Vec::new();
    for (candidate, ids) in &refs {
        let mut proven = false;
        let mut seen: Vec<String> = Vec::new();
        for id in ids {
            let Some(sentence) = sentences.get(id) else {
                continue;
            };
            let tokens = tokenize_text(sentence)
                .unwrap_or_else(|e| panic!("example {id} for {candidate} tokenizes: {e}"));
            let translated =
                lookup_tokens_translations(&tokens, &NativeLanguage::Russian, sentence);
            for token in &translated {
                if token.surface_form == *candidate {
                    seen.push(format!(
                        "pos={:?} has_popup={}",
                        token.pos,
                        token_has_popup(token)
                    ));
                }
                if is_clickable_candidate_token(token, candidate) {
                    proven = true;
                }
            }
        }
        if !proven {
            failures.push(format!(
                "{candidate}: no example tokenizes into a clickable token (matching tokens: {})",
                if seen.is_empty() {
                    "none".to_string()
                } else {
                    seen.join("; ")
                }
            ));
        }
    }

    // Assert
    assert!(
        failures.is_empty(),
        "token_popup_candidates: {} candidate(s) cannot complete the token-popup-add \
         chain:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
