//! Companion candidate selection (uwuwu#1865).
//!
//! Own file keeps `knowledge/mod.rs` under its qlty budget: the companion
//! rule touches one function and does not belong in the domain god-module.

use std::collections::HashSet;

use super::{MAX_COMPANION_WORDS, word_key};

/// Companion candidates of a kanji: the first surface of each identity
/// family in `popular_words`, capped by [`MAX_COMPANION_WORDS`]. A rare
/// い-form later in the list must not displace the noun that stands
/// earlier (煙 must not lose its slot to 煙い).
pub(super) fn companion_candidates(popular_words: &[String]) -> Vec<&String> {
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut candidates = Vec::new();
    for word in popular_words {
        if !seen_keys.insert(word_key(word).as_str().to_string()) {
            continue;
        }
        candidates.push(word);
        if candidates.len() == MAX_COMPANION_WORDS {
            break;
        }
    }
    candidates
}
