//! Read-only scan of vocabulary cards by the checked word key (uwuwu#1759).
//!
//! The scan uses the frozen alias table, not re-tokenization: stored words
//! are not fixed points of the tokenizer and retokenizing them renames
//! independent dictionary articles (ADR-039, #1463). Nothing is mutated.

use std::collections::HashMap;

use super::word_identity_key::word_key;
use super::{Card, CardType, KnowledgeSet};

/// One card in a duplicate group, with the memory snapshot used by reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordIdentityMember {
    pub card_id: ulid::Ulid,
    pub surface: String,
    pub stability: Option<u64>,
    pub reps: u32,
    pub marked_known: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordIdentityScanGroup {
    /// Kept for wire compatibility with the #1463 scan report.
    pub card_type: CardType,
    pub key: String,
    pub members: Vec<WordIdentityMember>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WordIdentityScanReport {
    pub groups: Vec<WordIdentityScanGroup>,
}

/// Result of the one-time, idempotent cleanup of historical duplicates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WordIdentityCleanupReport {
    pub groups_scanned: usize,
    pub groups_merged: usize,
    pub kept: Vec<(ulid::Ulid, String)>,
    pub removed: Vec<ulid::Ulid>,
    pub unresolved: Vec<String>,
}

impl WordIdentityScanReport {
    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    pub fn duplicate_cards(&self) -> usize {
        self.groups
            .iter()
            .map(|group| group.members.len().saturating_sub(1))
            .sum()
    }
}

/// Groups vocabulary cards by the checked key. Other card types are out of
/// scope; no card is mutated or saved.
pub fn scan_duplicate_cards(set: &KnowledgeSet) -> WordIdentityScanReport {
    let mut groups: HashMap<String, Vec<WordIdentityMember>> = HashMap::new();
    for (id, study) in set.study_cards() {
        if let Card::Vocabulary(vocab) = study.card() {
            groups
                .entry(word_key(vocab.word().text()).as_str().to_string())
                .or_default()
                .push(WordIdentityMember {
                    card_id: *id,
                    surface: vocab.word().text().to_string(),
                    stability: study.memory().stability().map(|value| value.value() as u64),
                    reps: study.memory().reps(),
                    marked_known: study.memory().is_known_card(),
                });
        }
    }

    let mut report = WordIdentityScanReport::default();
    for (key, mut members) in groups {
        if members.len() < 2 {
            continue;
        }
        members.sort_by_key(|member| member.card_id);
        report.groups.push(WordIdentityScanGroup {
            card_type: CardType::Vocabulary,
            key,
            members,
        });
    }
    report
        .groups
        .sort_by(|left, right| left.key.cmp(&right.key));
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::value_objects::Question;
    use crate::domain::{Card, StudyCard, VocabularyCard};

    fn card(word: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).unwrap(),
        ))
    }

    #[test]
    fn scan_reports_alias_duplicates_without_mutating_deck() {
        // Arrange
        let mut set = KnowledgeSet::new();
        set.create_card(card("祭")).unwrap();
        set.study_cards
            .insert(ulid::Ulid::new(), StudyCard::new(card("祭り")));
        let before = set.study_cards().len();

        // Act
        let report = scan_duplicate_cards(&set);

        // Assert
        assert_eq!(report.group_count(), 1);
        assert_eq!(report.duplicate_cards(), 1);
        assert_eq!(report.groups[0].key, "祭");
        assert_eq!(set.study_cards().len(), before);
    }

    #[test]
    fn scan_groups_hiragana_and_inflected_forms_into_one_key() {
        // Arrange
        let mut set = KnowledgeSet::new();
        for word in ["たべました", "たべる", "食べました", "食べる"] {
            set.study_cards
                .insert(ulid::Ulid::new(), StudyCard::new(card(word)));
        }

        // Act
        let report = scan_duplicate_cards(&set);

        // Assert
        assert_eq!(report.group_count(), 1);
        assert_eq!(report.groups[0].key, "食べる");
        assert_eq!(report.duplicate_cards(), 3);
    }

    #[test]
    fn scan_keeps_independent_articles_in_separate_groups() {
        // Arrange
        let mut set = KnowledgeSet::new();
        set.study_cards
            .insert(ulid::Ulid::new(), StudyCard::new(card("止める")));
        set.study_cards
            .insert(ulid::Ulid::new(), StudyCard::new(card("止む")));

        // Act
        let report = scan_duplicate_cards(&set);

        // Assert
        assert_eq!(report.group_count(), 0);
    }

    #[test]
    fn scan_ignores_example_card_pairs() {
        // Arrange
        let mut set = KnowledgeSet::new();
        set.study_cards.insert(
            ulid::Ulid::new(),
            StudyCard::new(Card::Example(crate::domain::ExampleCard::new("食べる", 7))),
        );
        set.study_cards.insert(
            ulid::Ulid::new(),
            StudyCard::new(Card::Example(crate::domain::ExampleCard::new("食べる", 7))),
        );

        // Act
        let report = scan_duplicate_cards(&set);

        // Assert
        assert_eq!(report.group_count(), 0);
    }
}
