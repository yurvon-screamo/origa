//! Orphan cleanup: phrase/grammar cards whose dictionary entries
//! vanished or whose grammar the user has not learned yet, plus the
//! permanent/transient classification of failed phrase ids.

use std::collections::HashSet;

use tracing::info;
use ulid::Ulid;

use crate::dictionary::grammar::{get_all_rule_ids, is_grammar_loaded};
use crate::dictionary::phrase::{get_all_index_ids, get_index_entry, is_phrases_loaded};
use crate::domain::Card;

use super::known_set::collect_known_grammar_rules;

pub(super) fn remove_orphaned_phrase_cards(user: &mut crate::domain::User) -> usize {
    if !is_phrases_loaded() {
        return 0;
    }

    let valid_ids = get_all_index_ids();

    // Collect known grammar rules BEFORE borrowing `user` for the iteration below.
    // The helper returns an owned `HashSet`, so the immutable borrow of `user`
    // ends here and the loop can subsequently borrow it again (NLL).
    let known_grammar = collect_known_grammar_rules(user.knowledge_set().study_cards());

    let orphaned_card_ids: Vec<Ulid> = user
        .knowledge_set()
        .study_cards()
        .iter()
        .filter_map(|(card_id, sc)| {
            if let Card::Phrase(phrase_card) = sc.card() {
                let phrase_id = phrase_card.phrase_id();

                // Check 1: stale — phrase_id is no longer present in the index.
                if !valid_ids.contains(phrase_id) {
                    return Some(*card_id);
                }

                // Check 2: grammar-ineligible — the phrase references grammar
                // rules the user has not learned yet. Such cards may have been
                // created under an older phrase_index where N3/N2 grammar was
                // not detected (g: []); once the index is re-enriched they must
                // be cleaned up.
                if let Some(entry) = get_index_entry(phrase_id) {
                    let grammar_eligible = entry
                        .grammar_rules()
                        .iter()
                        .all(|rule_id| known_grammar.contains(rule_id));
                    if !grammar_eligible {
                        return Some(*card_id);
                    }
                }
                // If the entry is somehow not loadable (defensive — should not
                // happen when `valid_ids` contains the id), keep the card.
            }
            None
        })
        .collect();

    let count = orphaned_card_ids.len();
    if count > 0 {
        info!(count, "Removing orphaned/grammar-ineligible phrase cards");
        for card_id in &orphaned_card_ids {
            if user.delete_card(*card_id).is_err() {
                tracing::warn!(%card_id, "Failed to delete orphaned phrase card");
            }
        }
    }
    count
}

pub(super) fn remove_orphaned_grammar_cards(user: &mut crate::domain::User) -> usize {
    if !is_grammar_loaded() {
        return 0;
    }

    let valid_ids = get_all_rule_ids();

    let orphaned_card_ids: Vec<Ulid> = user
        .knowledge_set()
        .study_cards()
        .iter()
        .filter_map(|(card_id, sc)| {
            if let Card::Grammar(grammar_card) = sc.card() {
                if !valid_ids.contains(grammar_card.rule_id()) {
                    return Some(*card_id);
                }
            }
            None
        })
        .collect();

    let count = orphaned_card_ids.len();
    if count > 0 {
        info!(count, "Removing orphaned grammar cards");
        for card_id in &orphaned_card_ids {
            if user.delete_card(*card_id).is_err() {
                tracing::warn!(%card_id, "Failed to delete orphaned grammar card");
            }
        }
    }
    count
}

pub fn classify_orphaned_phrases(failed_phrase_ids: &[Ulid]) -> (HashSet<Ulid>, HashSet<Ulid>) {
    use crate::dictionary::phrase::{get_chunk_id, is_chunk_loaded};

    let permanent: HashSet<Ulid> = failed_phrase_ids
        .iter()
        .filter(|id| match get_chunk_id(id) {
            None => true,
            Some(chunk_id) => is_chunk_loaded(chunk_id),
        })
        .copied()
        .collect();

    let transient: HashSet<Ulid> = failed_phrase_ids
        .iter()
        .copied()
        .filter(|id| !permanent.contains(id))
        .collect();

    (permanent, transient)
}

pub fn delete_phrase_cards_by_phrase_ids(
    user: &mut crate::domain::User,
    phrase_ids: &HashSet<Ulid>,
) -> usize {
    let card_ids_to_delete: Vec<Ulid> = user
        .knowledge_set()
        .study_cards()
        .iter()
        .filter_map(|(card_id, sc)| {
            if let Card::Phrase(phrase_card) = sc.card() {
                if phrase_ids.contains(phrase_card.phrase_id()) {
                    return Some(*card_id);
                }
            }
            None
        })
        .collect();

    let count = card_ids_to_delete.len();
    if count > 0 {
        for card_id in &card_ids_to_delete {
            if user.delete_card(*card_id).is_err() {
                tracing::warn!(%card_id, "Failed to delete orphaned phrase card");
            }
        }
        info!(count, "Deleted orphaned phrase cards by phrase ID");
    }
    count
}
