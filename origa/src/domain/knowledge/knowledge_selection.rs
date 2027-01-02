//! Lesson selection from the set: due-core ordering under a new-card policy and the example premiere.

use ulid::Ulid;

use crate::domain::{
    DailyBudget, JlptContent, NativeLanguage, OrigaError, RateMode, Rating, srs::rate_memory,
};

use super::example_companions;
use super::lesson_builder;
use super::{KnowledgeSet, LessonData, LessonRandomizer, NewCardPolicy};

impl KnowledgeSet {
    /// Вариант с явной политикой новых карт: `Exclude` держит незнакомые
    /// карты вне урока независимо от пути попадания (впрыск/избранное/
    /// padding); фразы освобождены.
    pub fn cards_to_lesson_with_policy(
        &self,
        budget: DailyBudget,
        jlpt_content: &JlptContent,
        native_language: NativeLanguage,
        new_card_policy: NewCardPolicy,
        randomizer: &mut LessonRandomizer,
    ) -> LessonData {
        let core = lesson_builder::build_lesson_core(
            self,
            budget.new_cards_per_day(),
            jlpt_content,
            native_language,
            new_card_policy,
            randomizer,
        );
        // uwuwu #3447: kanji companion words are no longer mixed into the
        // lesson — word reading is checked by the deck words themselves.
        let with_core = core;
        let with_core = match new_card_policy {
            NewCardPolicy::Inject => with_core,
            NewCardPolicy::Exclude => {
                lesson_builder::drop_new_cards(with_core, self, new_card_policy)
            },
        };
        let interleaved = lesson_builder::interleave_core_by_type(with_core);
        // NEW anchored phrases are capped per LESSON (not per day): every
        // lesson of the day receives the full allowance, so an evening
        // lesson is no longer starved by a morning one (see DailyBudget).
        let mut phrase_new_budget = budget.new_phrases_per_lesson();
        let with_phrases = lesson_builder::add_phrases(
            interleaved,
            self,
            native_language,
            &mut phrase_new_budget,
            randomizer,
        );
        let spaced = lesson_builder::redistribute_core_for_spacing(with_phrases);
        // FINAL layout pass (#528): example companions attach to their
        // words with a random gap. Must run after every reshuffling pass
        // (interleave / redistribute) — those would carry the companion
        // away from the word it belongs to.
        let with_premieres =
            example_companions::attach_example_companions(spaced, self, randomizer);
        // #528 v3: due example SRS cards mix in last («like phrases»):
        // own schedule, deduped against every slot the lesson has.
        let with_due_examples = example_companions::mix_due_example_cards(
            with_premieres,
            self,
            chrono::Utc::now(),
            randomizer,
        );
        // uwuwu #3447: LAST pass — the kanji triad steps must stay
        // consecutive; interleave/spacing above would separate them.
        lesson_builder::expand_kanji_triads(with_due_examples, self, native_language, randomizer)
    }
    /// #528 v3: the PREMIERE first review of a freshly created example
    /// card — memory only. Deliberately bypasses `rate_card`: a premiere
    /// is not a review (no daily-history marks, no ghost ladder, not
    /// counted in the lesson progress).
    pub fn apply_example_premiere(
        &mut self,
        card_id: Ulid,
        rating: Rating,
    ) -> Result<(), OrigaError> {
        let card = self
            .study_cards
            .get_mut(&card_id)
            .ok_or(OrigaError::CardNotFound { card_id })?;
        let memory_state = rate_memory(RateMode::PhraseReview, rating, card.memory())?;
        card.apply_review(memory_state, rating);
        Ok(())
    }
}
