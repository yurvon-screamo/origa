//! Rating and lifecycle: rate/favorite/known transitions, daily history upkeep and word-identity cleanup.

#[cfg(test)]
use std::collections::HashMap;

use chrono::Utc;
use ulid::Ulid;

use crate::domain::{OrigaError, RateMode, Rating, RatingContext, local_day, srs::rate_memory};

#[cfg(test)]
use super::StudyCard;
use super::word_identity;
use super::{Card, KnowledgeSet, WordIdentityCleanupReport};

impl KnowledgeSet {
    pub(crate) fn rate_card(
        &mut self,
        card_id: Ulid,
        rating: Rating,
        mode: RateMode,
        context: RatingContext,
    ) -> Result<(), OrigaError> {
        if let Some(card) = self.study_cards.get_mut(&card_id) {
            let was_new = card.memory().is_new();
            let is_phrase = matches!(card.card(), Card::Phrase(_));
            let is_word_card = !matches!(card.card(), Card::Phrase(_) | Card::Example(_));
            // Просрочка считается по расписанию ДО ревью: после apply_review
            // next_review_date уже перезаписан.
            let pre_review_due = card.memory().next_review_date().copied();
            let effective_mode = match mode {
                RateMode::ShortTerm | RateMode::OnboardingScoring => mode,
                _ => match card.card() {
                    Card::Phrase(_) | Card::Example(_) => RateMode::PhraseReview,
                    Card::Grammar(_) => RateMode::GrammarReview,
                    Card::Kanji(_) => RateMode::KanjiReview,
                    Card::Vocabulary(_) | Card::Counter(_) => mode,
                },
            };

            let memory_state = rate_memory(effective_mode, rating, card.memory())?;
            card.apply_review(memory_state, rating);
            card.handle_favorite_rating(rating);
            if context == RatingContext::Explicit {
                card.apply_ghost_transition(rating, was_new);
            }
            self.update_history(rating, was_new, is_phrase, mode);
            if is_word_card {
                self.insights.record(
                    local_day::local_offset(),
                    Utc::now(),
                    pre_review_due,
                    rating,
                );
            }
            Ok(())
        } else {
            Err(OrigaError::CardNotFound { card_id })
        }
    }
    pub(crate) fn toggle_favorite(&mut self, card_id: Ulid) -> Result<(), OrigaError> {
        self.study_cards
            .get_mut(&card_id)
            .map(|card| card.toggle_favorite())
            .ok_or(OrigaError::CardNotFound { card_id })
    }
    /// Мини-оценка связки счётного суффикса: переоценивает ТОЛЬКО память
    /// этой ячейки в режиме `CounterReview`, мимо `rate_card` — семантика
    /// карты, другие связки и дневная статистика не затрагиваются.
    pub fn rate_counter_binding(
        &mut self,
        card_id: Ulid,
        number: u8,
        rating: Rating,
    ) -> Result<(), OrigaError> {
        let study_card = self
            .study_cards
            .get_mut(&card_id)
            .ok_or(OrigaError::CardNotFound { card_id })?;
        study_card.apply_counter_binding_review(number, rating)
    }
    fn update_history(&mut self, rating: Rating, was_new: bool, is_phrase: bool, mode: RateMode) {
        self.stats
            .update(&self.study_cards, rating, was_new, is_phrase, mode);
    }
    /// Idempotent cleanup of historical duplicates by the checked key.
    ///
    /// The winner is the card already stored under the canonical spelling,
    /// otherwise the smallest Ulid. Memory from all losers is merged into
    /// the winner; losers are removed with an id tombstone but without
    /// touching the dismissed-companion blocklist. No vocabulary card
    /// content is rewritten; example cards follow their word's key only
    /// when the canonical vocabulary card exists. Sync
    /// calls the same resolver so a remote variant cannot win by merge order.
    pub fn cleanup_word_identity(&mut self) -> WordIdentityCleanupReport {
        self.cleanup_impl(true)
    }
    /// Sync path: resolve collisions without building the `unresolved` list
    /// (that report belongs to the startup scan, not to every merge).
    pub(super) fn cleanup_for_merge(&mut self) {
        let _ = self.cleanup_impl(false);
    }
    fn cleanup_impl(&mut self, include_unresolved: bool) -> WordIdentityCleanupReport {
        let mut report = WordIdentityCleanupReport::default();
        word_identity::resolve_vocabulary_groups(self, &mut report);
        word_identity::resolve_example_groups(self, &mut report);
        if include_unresolved {
            word_identity::collect_unresolved(self, &mut report);
        }
        self.recalculate_daily_stats();
        report
    }
    pub(super) fn recalculate_daily_stats(&mut self) {
        self.stats.recalculate(&self.study_cards);
    }
    pub fn mark_card_as_known(&mut self, card_id: Ulid) -> Result<(), OrigaError> {
        use crate::domain::memory::{
            Difficulty, KNOWN_CARD_STABILITY_THRESHOLD, MemoryState, Rating, Stability,
        };
        use chrono::{Duration, Utc};

        if let Some(card) = self.study_cards.get_mut(&card_id) {
            // Известная карта: повторное «Знаю» обновляет только отметку —
            // память не трогаем (без раздувания reps и сброса стабильности).
            if card.memory().is_known_card() {
                card.stamp_marked_known(Utc::now());
                return Ok(());
            }

            let stability = KNOWN_CARD_STABILITY_THRESHOLD + 1.0;
            let memory = MemoryState::new(
                Stability::new(stability).unwrap_or_else(|error| {
                    tracing::warn!(%error, stability, "known-card stability rejected, scheduling from zero");
                    Stability::ZERO
                }),
                Difficulty::new(3.0).unwrap_or(Difficulty::INITIAL),
                Utc::now() - Duration::days(1),
            );
            card.apply_review(memory, Rating::Easy);
            // Счётный суффикс: «знаю» распространяется на все связки —
            // иначе первый композитный показ дриллил бы полную таблицу.
            card.mark_all_counter_bindings_known();
            card.handle_favorite_rating(Rating::Easy);
            card.stamp_marked_known(Utc::now());
            Ok(())
        } else {
            Err(OrigaError::CardNotFound { card_id })
        }
    }
    /// Закрытие руки знакомства: каждой ещё
    /// новой карте руки сидируется состояние памяти с первым ревью в
    /// `first_due`; уже незнакомость потерявшие карты пропускаются
    /// (идемпотентность как у `mark_card_as_known`). Дневной лимит
    /// списывается одной операцией за фактически сидированные карты.
    pub fn complete_acquaintance_hand(
        &mut self,
        card_ids: &[Ulid],
        first_due: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), OrigaError> {
        use crate::domain::acquaintance::build_seeded_memory_state;

        let mut seeded = 0usize;
        for card_id in card_ids {
            let Some(card) = self.study_cards.get_mut(card_id) else {
                return Err(OrigaError::CardNotFound { card_id: *card_id });
            };
            if !card.memory().is_new() {
                continue;
            }
            let memory_state = build_seeded_memory_state(first_due)?;
            card.seed_first_review(memory_state);
            seeded += 1;
        }

        if seeded > 0 {
            self.stats
                .register_acquaintance_completions(&self.study_cards, seeded);
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn study_cards_mut_for_test(&mut self) -> &mut HashMap<Ulid, StudyCard> {
        &mut self.study_cards
    }
}
