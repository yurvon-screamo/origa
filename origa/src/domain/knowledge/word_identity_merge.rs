//! Sync merge helpers for the checked word key (uwuwu#1759).
//!
//! Kept out of `knowledge/mod.rs`: that file is already above the repo's
//! complexity budget, and the merge path has its own distinct rules.

use std::collections::{HashMap, HashSet};

use super::word_identity::merge_loser_memory_into_group;
use super::{Card, ImportDedupKey, KnowledgeSet, StudyCard};
use ulid::Ulid;

/// Exact (card type, content key) collision for non-vocabulary cards.
/// Vocabulary and example cards bypass it on sync so their memory can be
/// merged into the deterministic winner by the cleanup resolver.
fn has_exact_duplicate(set: &KnowledgeSet, card: &Card) -> bool {
    let key = ImportDedupKey::new(card);
    set.study_cards()
        .values()
        .any(|existing| ImportDedupKey::new(existing.card()) == key)
}

/// Admit all the other device's cards first. Memory transfer for cards under
/// a local tombstone is deferred until every incoming winner is present, so
/// the result does not depend on hash-map order.
pub(super) fn merge_incoming(set: &mut KnowledgeSet, incoming: &HashMap<Ulid, StudyCard>) {
    let mut tombstoned = Vec::new();
    for (id, study_card) in incoming {
        if set.deleted_cards().contains(id) {
            tombstoned.push((*id, study_card.clone()));
            continue;
        }
        if let Some(existing_card) = set.study_cards.get_mut(id) {
            existing_card.merge(study_card);
            continue;
        }
        if matches!(study_card.card(), Card::Vocabulary(_) | Card::Example(_))
            || !has_exact_duplicate(set, study_card.card())
        {
            set.study_cards.insert(*id, study_card.clone());
        }
    }
    for (id, card) in tombstoned {
        merge_loser_memory_into_group(set, id, &card);
    }
}

pub(super) fn merge_deleted(set: &mut KnowledgeSet, deleted: &HashSet<Ulid>) {
    for deleted_id in deleted {
        if let Some(loser) = set.study_cards.get(deleted_id).cloned() {
            merge_loser_memory_into_group(set, *deleted_id, &loser);
        }
        set.study_cards.remove(deleted_id);
        set.deleted_cards.insert(*deleted_id);
    }
}
