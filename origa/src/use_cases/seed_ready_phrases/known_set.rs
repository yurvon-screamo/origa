//! The user's known set for seeding: known grammar rules, the
//! combined known-vocab hash, and the phrase ids already seeded.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use ulid::Ulid;

use crate::domain::{Card, StudyCard};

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

pub(super) fn compute_combined_hash(
    known_words: &HashSet<String>,
    known_grammar: &HashSet<Ulid>,
) -> u32 {
    use std::collections::hash_map::DefaultHasher;

    let mut hasher = DefaultHasher::new();

    let mut words: Vec<&String> = known_words.iter().collect();
    words.sort();
    for word in &words {
        word.hash(&mut hasher);
    }

    let mut rules: Vec<&Ulid> = known_grammar.iter().collect();
    rules.sort();
    for rule in &rules {
        rule.hash(&mut hasher);
    }

    hasher.finish() as u32
}

pub(super) fn collect_existing_phrase_ids(study_cards: &HashMap<Ulid, StudyCard>) -> HashSet<Ulid> {
    study_cards
        .values()
        .filter_map(|sc| {
            if let Card::Phrase(phrase_card) = sc.card() {
                Some(*phrase_card.phrase_id())
            } else {
                None
            }
        })
        .collect()
}
