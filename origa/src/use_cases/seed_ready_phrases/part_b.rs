//! Part of `seed_ready_phrases.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn remove_orphaned_grammar_cards(user: &mut crate::domain::User) -> usize {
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
