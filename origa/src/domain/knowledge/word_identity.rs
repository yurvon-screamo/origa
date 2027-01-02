//! Scan and cleanup of vocabulary cards by the checked word key (uwuwu#1759).
//!
//! The key comes from the frozen alias table, not from re-tokenization:
//! stored words are not fixed points of the tokenizer and retokenizing them
//! renames independent dictionary articles (ADR-039, #1463). `scan_duplicate_cards`
//! is read-only; the `resolve_*` helpers mutate a deck during cleanup.

use std::collections::HashMap;

use super::word_identity_key::word_key;
use super::{Card, CardType, KnowledgeSet};

/// One card in a duplicate group, with the memory snapshot used by reports.
#[derive(Debug, Clone, PartialEq)]
pub struct WordIdentityMember {
    pub card_id: ulid::Ulid,
    pub surface: String,
    pub stability: Option<f64>,
    pub reps: u32,
    pub marked_known: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordIdentityScanGroup {
    /// Vocabulary cards only today; retained from the #1463 report shape.
    pub card_type: CardType,
    pub key: String,
    pub members: Vec<WordIdentityMember>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordIdentityScanReport {
    pub groups: Vec<WordIdentityScanGroup>,
}

/// Result of the one-time, idempotent cleanup of historical duplicates.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordIdentityCleanupReport {
    pub groups_scanned: usize,
    pub groups_merged: usize,
    pub examples_rebased: usize,
    /// Lone kana cards rewritten onto their canonical surface
    /// (uwuwu#3600 slice 3). Counts as a real write for the caller.
    pub cards_rewritten: usize,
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
                    stability: study.memory().stability().map(|value| value.value()),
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

/// Resolves vocabulary groups into one canonical winner each.
pub(super) fn resolve_vocabulary_groups(
    set: &mut super::KnowledgeSet,
    report: &mut WordIdentityCleanupReport,
) {
    let mut groups: HashMap<String, Vec<ulid::Ulid>> = HashMap::new();
    for (id, study) in set.study_cards() {
        if let Card::Vocabulary(vocab) = study.card() {
            groups
                .entry(word_key(vocab.word().text()).as_str().to_string())
                .or_default()
                .push(*id);
        }
    }

    for (key, mut ids) in groups {
        if ids.len() < 2 {
            continue;
        }
        ids.sort_unstable();
        report.groups_scanned += 1;
        let winner = ids
            .iter()
            .copied()
            .find(|id| {
                set.get_card(*id).is_some_and(
                    |sc| matches!(sc.card(), Card::Vocabulary(vocab) if vocab.word().text() == key),
                )
            })
            .unwrap_or(ids[0]);
        for loser in ids.iter().copied().filter(|id| *id != winner) {
            remove_into_winner(set, winner, loser, report);
        }
        report.kept.push((winner, key));
        report.groups_merged += 1;
    }
}

/// Rewrites a lone kana vocabulary card onto its canonical surface
/// (uwuwu#3600 slice 3). Runs after `resolve_vocabulary_groups`, so a
/// card that still carries a kana-only Japanese side has no canonical
/// twin in the deck; without the rewrite its answer lookup would miss
/// once the kana dictionary article is gone. The card keeps its id and
/// memory: only the card content is replaced. Idempotent: a rewritten
/// surface is a fixed point of the key, and a kana card that returns
/// through sync merge is rewritten or merged again by the next pass.
pub(super) fn rewrite_lone_kana_cards(
    set: &mut super::KnowledgeSet,
    report: &mut WordIdentityCleanupReport,
) {
    let ids: Vec<ulid::Ulid> = set.study_cards().keys().copied().collect();
    for id in ids {
        let rewritten = match set.get_card(id).map(|study| study.card()) {
            Some(super::Card::Vocabulary(vocab)) => vocab.lone_kana_canonical_rewrite(),
            _ => None,
        };
        if let Some(new_card) = rewritten {
            if let Some(study) = set.study_cards.get_mut(&id) {
                study.replace_card(super::Card::Vocabulary(new_card));
                report.cards_rewritten += 1;
            }
        }
    }
}

/// Rebases example cards onto their word's key and resolves duplicate
/// (word key, sentence id) pairs the same way as vocabulary groups.
pub(super) fn resolve_example_groups(
    set: &mut super::KnowledgeSet,
    report: &mut WordIdentityCleanupReport,
) {
    let mut groups: HashMap<(String, u32), Vec<ulid::Ulid>> = HashMap::new();
    for (id, study) in set.study_cards() {
        if let Card::Example(example) = study.card() {
            groups
                .entry((
                    word_key(example.word()).as_str().to_string(),
                    example.sentence_id(),
                ))
                .or_default()
                .push(*id);
        }
    }

    for ((key, sentence_id), mut ids) in groups {
        ids.sort_unstable();
        // An example follows its word onto the checked key only together
        // with a real vocabulary merge: a card under the canonical spelling
        // must exist. Otherwise the surviving example stays as typed —
        // rebasing would attach it to a word the deck does not own, and the
        // companion pass would then create a second example.
        let can_rebase = has_vocabulary_card(set, &key);
        // The winner is the example under a surface the family card owns,
        // whatever the rebase verdict: with a lone variant card the own
        // example must survive, otherwise the competitors rebase into an
        // orphan and the companion pass creates a second example.
        let winner = ids
            .iter()
            .copied()
            .find(|id| {
                set.get_card(*id).is_some_and(|sc| {
                    matches!(sc.card(), Card::Example(example) if has_vocabulary_card(set, example.word()))
                })
            })
            .unwrap_or(ids[0]);
        for loser in ids.iter().copied().filter(|id| *id != winner) {
            remove_into_winner(set, winner, loser, report);
        }
        if !can_rebase {
            continue;
        }
        if let Some(winner_card) = set.study_cards.get_mut(&winner) {
            let Card::Example(example) = winner_card.card() else {
                continue;
            };
            if example.word() != key {
                winner_card.replace_card(Card::Example(super::ExampleCard::new(key, sentence_id)));
                report.examples_rebased += 1;
            }
        }
    }
}

fn has_vocabulary_card(set: &super::KnowledgeSet, surface: &str) -> bool {
    set.study_cards().iter().any(
        |(_, sc)| matches!(sc.card(), Card::Vocabulary(vocab) if vocab.word().text() == surface),
    )
}

fn remove_into_winner(
    set: &mut super::KnowledgeSet,
    winner: ulid::Ulid,
    loser: ulid::Ulid,
    report: &mut WordIdentityCleanupReport,
) {
    let Some(loser_card) = set.study_cards.remove(&loser) else {
        return;
    };
    if let Some(winner_card) = set.study_cards.get_mut(&winner) {
        winner_card.merge(&loser_card);
    }
    set.deleted_cards.insert(loser);
    report.removed.push(loser);
}

/// A tombstoned loser can still carry reviews made on a device that had not
/// seen the cleanup. Merge that memory into the deterministic winner of the
/// key group before the loser is dropped.
/// `excluded` holds ids that are tombstoned in the same batch: a card that is
/// about to disappear cannot win the group, whatever order the batch is read.
pub(super) fn merge_loser_memory_into_group_excluding(
    set: &mut super::KnowledgeSet,
    loser_id: ulid::Ulid,
    loser: &super::StudyCard,
    excluded: &std::collections::HashSet<ulid::Ulid>,
) {
    // A card removed by the user is a deliberate deletion, not a cleanup
    // loser: its reviews must not migrate into a neighbouring word. The
    // marker is the surface or the word's key (or `word:sid` for examples),
    // written by `delete_card` and unioned by merge. Accepted boundary by
    // the owner: a variant deleted on one device suppresses a loser with
    // the same checked key on another — including the canonical spelling.
    // Quoted decision: «Варианта А» (uwuwu#1759).
    let marker = match loser.card() {
        super::Card::Vocabulary(vocab) => Some(vocab.word().text().to_string()),
        super::Card::Example(example) => {
            Some(format!("{}:{}", example.word(), example.sentence_id()))
        },
        _ => None,
    };
    if marker.is_some_and(|marker| set.deleted_companion_words.contains(&marker)) {
        return;
    }
    let candidates: Vec<ulid::Ulid> = set
        .study_cards()
        .iter()
        .filter(|(id, sc)| {
            **id != loser_id && !excluded.contains(id) && same_key_group(loser.card(), sc.card())
        })
        .map(|(id, _)| *id)
        .collect();
    let Some(winner) = candidates
        .iter()
        .copied()
        .find(|id| is_canonical_winner(set.get_card(*id), loser.card()))
        .or_else(|| candidates.iter().copied().min())
    else {
        return;
    };
    if let Some(winner_card) = set.study_cards.get_mut(&winner) {
        winner_card.merge(loser);
    }
}

fn same_key_group(left: &super::Card, right: &super::Card) -> bool {
    match (left, right) {
        (super::Card::Vocabulary(a), super::Card::Vocabulary(b)) => {
            word_key(a.word().text()) == word_key(b.word().text())
        },
        (super::Card::Example(a), super::Card::Example(b)) => {
            word_key(a.word()) == word_key(b.word()) && a.sentence_id() == b.sentence_id()
        },
        _ => false,
    }
}

fn is_canonical_winner(candidate: Option<&super::StudyCard>, loser: &super::Card) -> bool {
    let (Some(candidate), super::Card::Vocabulary(loser)) = (candidate, loser) else {
        return false;
    };
    let super::Card::Vocabulary(word) = candidate.card() else {
        return false;
    };
    let key = word_key(loser.word().text());
    word.word().text() == key.as_str()
}

pub(super) fn collect_unresolved(
    set: &super::KnowledgeSet,
    report: &mut WordIdentityCleanupReport,
) {
    report.unresolved = super::word_identity_key::WORD_CANDIDATES
        .iter()
        .filter(|surface| {
            set.study_cards().values().any(|sc| {
                matches!(sc.card(), Card::Vocabulary(vocab) if vocab.word().text() == **surface)
            })
        })
        .map(|surface| surface.to_string())
        .collect();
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
    fn scan_exposes_the_deck_member_ids_and_their_memory_snapshot() {
        // Arrange: four historical surfaces with deliberately different
        // memory, including one card the learner already marked as known.
        let mut set = KnowledgeSet::new();
        let forms = [
            ("たべました", 1_u32, 3.0, false),
            ("たべる", 2, 4.0, false),
            ("食べました", 3, 5.0, false),
            (
                "食べる",
                4,
                crate::domain::memory::KNOWN_CARD_STABILITY_THRESHOLD + 1.0,
                true,
            ),
        ];
        let deck_ids: Vec<ulid::Ulid> = (1..=forms.len())
            .map(|byte| ulid::Ulid::from_bytes([byte as u8; 16]))
            .collect();
        for (index, (word, reps, stability, marked_known)) in forms.into_iter().enumerate() {
            let mut study = StudyCard::new(card(word));
            for _ in 0..reps {
                let state = crate::domain::memory::MemoryState::new(
                    crate::domain::memory::Stability::new(stability).unwrap(),
                    crate::domain::memory::Difficulty::new(2.0).unwrap(),
                    chrono::Utc::now(),
                );
                study.apply_review(state, crate::domain::Rating::Good);
            }
            if marked_known {
                study.stamp_marked_known(chrono::Utc::now());
            }
            set.study_cards.insert(deck_ids[index], study);
        }

        // Act
        let report = scan_duplicate_cards(&set);

        // Assert: every group member points at the real deck card and carries
        // that card's own memory — the report is actionable for cleanup.
        assert_eq!(report.group_count(), 1);
        let group = &report.groups[0];
        assert_eq!(group.card_type, CardType::Vocabulary);
        assert_eq!(group.key, "食べる");
        assert_eq!(report.duplicate_cards(), 3);
        assert_eq!(group.members.len(), 4);
        for (index, (word, reps, stability, marked_known)) in forms.into_iter().enumerate() {
            let member = group
                .members
                .iter()
                .find(|member| member.surface == word)
                .unwrap_or_else(|| panic!("missing {word} in the scan report"));
            assert_eq!(member.card_id, deck_ids[index]);
            assert_eq!(member.reps, reps);
            assert_eq!(member.stability, Some(stability));
            assert_eq!(member.marked_known, marked_known);
        }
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
