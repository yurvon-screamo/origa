//! Whole-pack identity collapse for the Anki import (uwuwu#1865).
//!
//! The pack is known as a whole before the first card is created, so a
//! family that arrives as both the base and the い-form yields one card.
//! Own file keeps `import_anki_pack.rs` under its qlty budget.

use std::collections::HashSet;

use crate::domain::{VocabularyCard, keeps_in_batch};

/// Splits the pack into survivors and dropped surfaces: a member of a
/// family is dropped when the canonical spelling of the same key is also
/// part of the pack. A lone base form survives as typed.
pub(crate) fn collapse_pending_cards(
    pending: Vec<VocabularyCard>,
) -> (Vec<VocabularyCard>, Vec<String>) {
    let batch: HashSet<String> = pending
        .iter()
        .map(|card| card.word().text().to_string())
        .collect();
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    for card in pending {
        if keeps_in_batch(card.word().text(), &batch) {
            kept.push(card);
        } else {
            dropped.push(card.word().text().to_string());
        }
    }
    (kept, dropped)
}
