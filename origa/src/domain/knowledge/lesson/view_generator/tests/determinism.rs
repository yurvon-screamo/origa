//! Determinism of the unordered passes (UC-1854-2): a seeded hand must
//! not depend on the map walk of the knowledge set.

use crate::domain::knowledge::KnowledgeSet;
use crate::domain::memory::{Difficulty, MemoryState, Stability};
use crate::domain::value_objects::NativeLanguage;
use crate::domain::{Card, GrammarRuleCard, StudyCard};
use chrono::Utc;
use ulid::Ulid;

use super::super::LessonViewGenerator;

/// Four known grammar rules, inserted in the given order.
fn grammar_set(reversed: bool) -> KnowledgeSet {
    let mut ks = KnowledgeSet::new();
    let mut pairs: Vec<(Ulid, Ulid)> = (0u128..4)
        .map(|i| (Ulid::from(7_100 + i), Ulid::from(7_000 + i)))
        .collect();
    if reversed {
        pairs.reverse();
    }
    for (card_id, rule_id) in pairs {
        ks.study_cards.insert(
            card_id,
            StudyCard::new(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id))),
        );
        ks.study_cards_mut_for_test()
            .get_mut(&card_id)
            .unwrap()
            .seed_first_review(MemoryState::new(
                Stability::new(5.0).unwrap(),
                Difficulty::new(5.0).unwrap(),
                Utc::now(),
            ));
    }
    ks
}

#[test]
fn known_grammars_keep_the_id_order_whatever_the_insertion_order() {
    // Arrange: the same four rules in two insertion orders; the mutated
    // word of a grammar-mutated view is drawn from this list.
    let forward = grammar_set(false);
    let backward = grammar_set(true);

    // Act
    let rules = |ks: &KnowledgeSet| -> Vec<Ulid> {
        let generator = LessonViewGenerator::new(ks, NativeLanguage::Russian);
        generator
            .known_grammars
            .iter()
            .map(|rule| *rule.rule_id())
            .collect()
    };
    let first = rules(&forward);
    let second = rules(&backward);

    // Assert
    assert_eq!(first.len(), 4, "fixture sanity: every rule is known");
    assert_eq!(first, second, "the same rules whatever the map walk");
    let sorted: Vec<Ulid> = (7_000u128..7_004).map(Ulid::from).collect();
    assert_eq!(first, sorted, "known rules are ordered by card id");
}
