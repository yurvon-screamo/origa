//! Card mutation: create/delete/update with uniqueness validation and the bulk-import dedup gate.

use std::collections::{HashMap, HashSet};

use crate::domain::OrigaError;
use ulid::Ulid;

use super::{Card, CardType, ImportDedupIndex, KnowledgeSet, StudyCard, word_key};

impl KnowledgeSet {
    pub fn delete_card(&mut self, card_id: Ulid) -> Result<(), OrigaError> {
        let removed = self
            .study_cards
            .remove(&card_id)
            .ok_or(OrigaError::CardNotFound { card_id })?;
        if let Card::Vocabulary(vocab) = removed.card() {
            let key = word_key(vocab.word().text());
            self.deleted_companion_words
                .insert(vocab.word().text().to_string());
            self.deleted_companion_words
                .insert(key.as_str().to_string());
        } else if let Card::Example(example) = removed.card() {
            self.deleted_companion_words.insert(format!(
                "{}:{}",
                example.word(),
                example.sentence_id()
            ));
        }
        self.deleted_cards.insert(card_id);
        if let Some(index) = &mut self.import_dedup_index {
            index.remove(removed.card());
        } else {
            self.recalculate_daily_stats();
        }
        Ok(())
    }
    pub fn update_card_content(&mut self, card_id: Ulid, new_card: Card) -> Result<(), OrigaError> {
        // Content replacement can break the bulk index invariant (one card ↔
        // one key: a `new_card` whose key is already owned by another card
        // would alias keys). Drop the index so subsequent `create_card` calls
        // degrade to the linear uniqueness scan — semantics preserved, and
        // the invariant cannot be violated. (Mirrors the `merge` policy.)
        self.import_dedup_index = None;
        let study_card = self
            .study_cards
            .get_mut(&card_id)
            .ok_or(OrigaError::CardNotFound { card_id })?;
        study_card.replace_card(new_card);
        Ok(())
    }
    pub fn create_card(&mut self, card: Card) -> Result<StudyCard, OrigaError> {
        let study_card = StudyCard::new(card);
        let card_id = *study_card.card_id();

        // Bulk-import mode checks uniqueness against the dedup index (O(1));
        // outside it, the linear scan keeps the single-card path as-is.
        if let Some(index) = &self.import_dedup_index {
            if index.rejects(study_card.card()) {
                return Err(OrigaError::DuplicateCard {
                    question: study_card.card().content_key(),
                });
            }
        } else {
            self.validate_unique_card(study_card.card())?;
        }

        if self
            .study_cards
            .insert(card_id, study_card.clone())
            .is_some()
        {
            return Err(OrigaError::DuplicateCard {
                question: study_card.card().content_key(),
            });
        }

        // A manually (re)created Vocabulary card clears the word from the
        // dismissed-companion blocklist: the user explicitly reintroduced it,
        // so a stale dismissal must not outlive the card.
        if let Card::Vocabulary(vocab) = study_card.card() {
            let key = word_key(vocab.word().text());
            self.deleted_companion_words.remove(vocab.word().text());
            self.deleted_companion_words.remove(key.as_str());
        }

        if let Some(index) = &mut self.import_dedup_index {
            index.insert(study_card.card());
        } else {
            self.recalculate_daily_stats();
        }
        Ok(study_card)
    }
    /// Enters bulk-import mode: builds a dedup index over the current cards
    /// (one [`ImportDedupKey`] per card) so `create_card` uniqueness checks
    /// are O(1) instead of a full scan, and daily-stats recalculation is
    /// deferred. Onboarding/Anki imports create thousands of cards; per-card
    /// full scans made those imports quadratic (the "N2 onboarding import is
    /// unusably slow" bug).
    pub(crate) fn begin_bulk_import(&mut self) {
        self.import_dedup_index = Some(ImportDedupIndex::from_cards(
            self.study_cards.values().map(|sc| sc.card()),
        ));
    }
    /// Leaves bulk-import mode: drops the dedup index and recalculates the
    /// daily stats once for the whole batch. The recalc is a pure function
    /// of the final card set plus the day's preserved counters, so it lands
    /// on the same today-item the per-card recalcs would have (the only
    /// divergence is a batch spanning the 04:00 day boundary, where the per-card
    /// path would additionally snapshot the previous day).
    pub(crate) fn end_bulk_import(&mut self) {
        self.import_dedup_index = None;
        self.recalculate_daily_stats();
    }
    pub fn deleted_cards(&self) -> &HashSet<Ulid> {
        &self.deleted_cards
    }

    #[cfg(test)]
    pub fn deleted_companion_words_for_test(&self) -> &HashSet<String> {
        &self.deleted_companion_words
    }
    /// The cards of every type in a fixed order — by card id, never by
    /// the iteration order of the map: quiz distractors are taken from
    /// these vectors by index, and a seeded lesson build must pick the
    /// same ones twice.
    pub(super) fn build_cards_by_type(&self) -> HashMap<CardType, Vec<Card>> {
        let mut map: HashMap<CardType, Vec<(Ulid, Card)>> = HashMap::new();
        for (id, study_card) in &self.study_cards {
            let card_type = CardType::from(study_card.card());
            map.entry(card_type)
                .or_default()
                .push((*id, study_card.card().clone()));
        }
        map.into_iter()
            .map(|(card_type, mut cards)| {
                cards.sort_by_key(|(id, _)| *id);
                let ordered = cards.into_iter().map(|(_, card)| card).collect();
                (card_type, ordered)
            })
            .collect()
    }
    /// One checked family is one card: a member of a family — the
    /// canonical spelling or a variant — is rejected when any card with the
    /// same key is already in the deck. The historical #1759 exemption (a
    /// canonical spelling may stand next to a variant) is retired: with the
    /// い-form families it was exactly the path that created a second card
    /// (uwuwu#1865).
    fn family_key_conflict(&self, card: &Card) -> bool {
        let Card::Vocabulary(vocab) = card else {
            return false;
        };
        let key = word_key(vocab.word().text());
        self.study_cards.values().any(|existing| {
            matches!(existing.card(), Card::Vocabulary(other) if word_key(other.word().text()) == key)
        })
    }
    fn validate_unique_card(&self, card: &Card) -> Result<(), OrigaError> {
        if self.study_cards.values().any(|c| match (card, c.card()) {
            (Card::Vocabulary(vocabulary_card), Card::Vocabulary(existing_vocabulary_card)) => {
                vocabulary_card.word() == existing_vocabulary_card.word()
            },
            (Card::Kanji(kanji_card), Card::Kanji(existing_kanji_card)) => {
                kanji_card.kanji() == existing_kanji_card.kanji()
            },
            (Card::Grammar(grammar_rule_card), Card::Grammar(existing_grammar_rule_card)) => {
                grammar_rule_card.rule_id() == existing_grammar_rule_card.rule_id()
            },
            (Card::Phrase(phrase_card), Card::Phrase(existing_phrase_card)) => {
                phrase_card.phrase_id() == existing_phrase_card.phrase_id()
            },
            (Card::Counter(counter_card), Card::Counter(existing_counter_card)) => {
                counter_card.suffix() == existing_counter_card.suffix()
            },

            _ => false,
        }) || self.family_key_conflict(card)
        {
            return Err(OrigaError::DuplicateCard {
                question: card.content_key(),
            });
        }

        Ok(())
    }
}
