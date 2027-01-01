//! Part of `seed_ready_phrases.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub fn collect_known_grammar_rules(study_cards: &HashMap<Ulid, StudyCard>) -> HashSet<Ulid> {
    study_cards
        .values()
        .filter_map(|sc| {
            if let Card::Grammar(grammar_card) = sc.card() {
                if sc.memory().is_in_progress() || sc.memory().is_known_card() {
                    return Some(*grammar_card.rule_id());
                }
            }
            None
        })
        .collect()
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
