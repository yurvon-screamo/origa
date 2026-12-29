use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ulid::Ulid;

use crate::dictionary::vocabulary::get_translation;
use crate::domain::{
    Card, CardType, DailyBudget, DailyLoad, JapaneseLevel, JlptContent, JlptProgress, KnowledgeSet,
    NativeLanguage, OrigaError, RateMode, Rating, RatingContext, ScoreContentResult, StudyCard,
    score_content,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordKnowledge {
    pub is_known: bool,
    pub meaning: Option<String>,
}

/// Marker stored inside `imported_sets` to signal that the user has finished
/// onboarding scoring. The companion `ONBOARDING_SKIPPED_KEY` marker (written
/// by the skip path) is treated equivalently by [`User::is_onboarding_completed`].
/// Reusing `imported_sets` avoids a schema migration: the field is already
/// `#[serde(default)]` and synced via `save_sync`.
pub const ONBOARDING_COMPLETED_KEY: &str = "__onboarding_completed__";
pub const ONBOARDING_SKIPPED_KEY: &str = "__onboarding_skipped__";
/// Разовый прогон миграции счётных суффиксов (issue #415): накатка фичи
/// на существующие колоды — событие одного запуска; новые счётчики после
/// накатки заводит кандидат анализа текста, повторных сканов нет.
pub const COUNTERS_MIGRATED_V1_KEY: &str = "__counters_migrated_v1__";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    id: Ulid,
    email: String,
    username: String,
    native_language: NativeLanguage,
    jlpt_progress: JlptProgress,
    #[serde(
        default,
        serialize_with = "crate::domain::serde_utils::option_u64_as_string::serialize",
        deserialize_with = "crate::domain::serde_utils::option_u64_as_string::deserialize"
    )]
    telegram_user_id: Option<u64>,
    knowledge_set: KnowledgeSet,

    #[serde(default)]
    updated_at: DateTime<Utc>,

    #[serde(default)]
    imported_sets: HashSet<String>,

    #[serde(default)]
    daily_load: DailyLoad,

    #[serde(default)]
    known_vocab_hash: u32,

    /// Cards the user marked "don't know" during onboarding scoring. Persisted
    /// per-click via `save_sync` so the scoring step can resume after an app
    /// restart and skip already-evaluated cards. Cleared by
    /// [`crate::use_cases::CompleteOnboardingScoringUseCase`] when onboarding
    /// finishes.
    #[serde(default)]
    onboarding_scoring_skipped: HashSet<Ulid>,
}

impl User {
    pub fn new(
        email: String,
        native_language: NativeLanguage,
        telegram_user_id: Option<u64>,
    ) -> Self {
        Self {
            id: Ulid::new(),
            username: email.split('@').next().unwrap_or(&email).to_string(),
            email,
            knowledge_set: KnowledgeSet::new(),
            jlpt_progress: JlptProgress::new(),
            native_language,
            telegram_user_id,
            updated_at: Utc::now(),
            imported_sets: HashSet::new(),
            daily_load: DailyLoad::default(),
            known_vocab_hash: 0,
            onboarding_scoring_skipped: HashSet::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_row(
        id: Ulid,
        email: String,
        username: String,
        jlpt_progress: JlptProgress,
        native_language: NativeLanguage,
        telegram_user_id: Option<u64>,
        knowledge_set: KnowledgeSet,
        updated_at: DateTime<Utc>,
        imported_sets: HashSet<String>,
        daily_load: DailyLoad,
        known_vocab_hash: u32,
    ) -> Self {
        Self {
            id,
            email,
            username,
            jlpt_progress,
            native_language,
            telegram_user_id,
            knowledge_set,
            updated_at,
            imported_sets,
            daily_load,
            known_vocab_hash,
            onboarding_scoring_skipped: HashSet::new(),
        }
    }

    pub fn merge(&mut self, another_user: &User) {
        // Remote is the source of truth for identity: a local record must not
        // override the canonical user id, otherwise saves on the same browser
        // get attributed to different ids and break cross-device sync.
        //
        // Defensive guard: a nil remote id means the remote trailbase_id failed
        // to decode. Propagating nil here would re-introduce the bug this merge
        // change is meant to prevent, so when the remote id is nil the local id
        // is left untouched (non-identity fields are still merged). Callers that
        // must never observe a nil remote should reject it upstream — see
        // `TrailBaseUserRepository::find_current`, which returns an error before
        // reaching merge when the decoded id is nil.
        if another_user.id != Ulid::nil() {
            self.id = another_user.id;
        }
        self.email = another_user.email.clone();
        self.username = another_user.username.clone();
        self.native_language = another_user.native_language;
        self.telegram_user_id = another_user.telegram_user_id;
        self.daily_load = another_user.daily_load;

        self.knowledge_set.merge(&another_user.knowledge_set);

        for set_id in &another_user.imported_sets {
            self.imported_sets.insert(set_id.clone());
        }

        for card_id in &another_user.onboarding_scoring_skipped {
            self.onboarding_scoring_skipped.insert(*card_id);
        }

        self.touch();
    }

    pub fn id(&self) -> Ulid {
        self.id
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn set_username(&mut self, username: String) {
        self.username = username;
    }

    pub fn current_japanese_level(&self) -> JapaneseLevel {
        self.jlpt_progress.current_level()
    }

    pub fn jlpt_progress(&self) -> &JlptProgress {
        &self.jlpt_progress
    }

    pub fn native_language(&self) -> &NativeLanguage {
        &self.native_language
    }

    pub fn set_native_language(&mut self, native_language: NativeLanguage) {
        self.native_language = native_language
    }

    pub fn knowledge_set(&self) -> &KnowledgeSet {
        &self.knowledge_set
    }

    /// #528 v3: the PREMIERE first review of a freshly created example
    /// card (memory only — no history/ghost marks). See
    /// KnowledgeSet::apply_example_premiere.
    pub fn apply_example_premiere(
        &mut self,
        card_id: Ulid,
        rating: Rating,
    ) -> Result<(), OrigaError> {
        self.knowledge_set.apply_example_premiere(card_id, rating)
    }

    #[cfg(test)]
    pub fn knowledge_set_mut(&mut self) -> &mut KnowledgeSet {
        &mut self.knowledge_set
    }

    pub fn telegram_user_id(&self) -> Option<&u64> {
        self.telegram_user_id.as_ref()
    }

    pub fn set_telegram_user_id(&mut self, telegram_user_id: Option<u64>) {
        self.telegram_user_id = telegram_user_id;
    }

    pub fn daily_load(&self) -> &DailyLoad {
        &self.daily_load
    }

    pub fn set_daily_load(&mut self, daily_load: DailyLoad) {
        self.daily_load = daily_load;
        self.touch();
    }

    /// Остаток дневного бюджета новых карт (uwuwu#3102, пункт 9 аудита):
    /// лимит по нагрузке минус изученные сегодня, без ухода в минус.
    pub fn daily_new_remaining(&self) -> usize {
        DailyBudget::from_load(self.daily_load)
            .new_cards_per_day()
            .saturating_sub(self.knowledge_set.new_cards_studied_today())
    }

    pub fn updated_at(&self) -> &DateTime<Utc> {
        &self.updated_at
    }

    fn touch(&mut self) {
        self.updated_at = Utc::now();
    }

    pub fn mark_set_as_imported(&mut self, set_id: String) {
        self.imported_sets.insert(set_id);
        self.touch();
    }

    pub fn mark_sets_as_imported(&mut self, set_ids: impl IntoIterator<Item = String>) {
        for set_id in set_ids {
            self.imported_sets.insert(set_id);
        }
        self.touch();
    }

    pub fn is_set_imported(&self, set_id: &str) -> bool {
        self.imported_sets.contains(set_id)
    }

    pub fn imported_sets(&self) -> &HashSet<String> {
        &self.imported_sets
    }

    pub fn known_vocab_hash(&self) -> u32 {
        self.known_vocab_hash
    }

    pub fn set_known_vocab_hash(&mut self, hash: u32) {
        self.known_vocab_hash = hash;
        self.touch();
    }

    /// Marks the onboarding scoring as finished. The user is no longer
    /// redirected to `/onboarding` on the next app start. Stored as a sentinel
    /// inside `imported_sets` so no schema migration is required.
    pub fn mark_onboarding_completed(&mut self) {
        self.imported_sets
            .insert(ONBOARDING_COMPLETED_KEY.to_string());
        self.touch();
    }

    /// Returns `true` when onboarding has reached a terminal state (either the
    /// user finished scoring or skipped it). Used as the single routing guard
    /// across `/home` and `/onboarding`.
    /// Разовая миграция счётчиков уже прогнана (issue #415).
    pub fn is_counters_migrated_v1(&self) -> bool {
        self.imported_sets.contains(COUNTERS_MIGRATED_V1_KEY)
    }

    /// Отметить разовую миграцию счётчиков выполненной.
    pub fn mark_counters_migrated_v1(&mut self) {
        self.mark_set_as_imported(COUNTERS_MIGRATED_V1_KEY.to_string());
    }

    pub fn is_onboarding_completed(&self) -> bool {
        self.imported_sets.contains(ONBOARDING_COMPLETED_KEY)
            || self.imported_sets.contains(ONBOARDING_SKIPPED_KEY)
    }

    /// Records a card the user marked "don't know" during onboarding scoring.
    /// Persisted through the regular `save` path so the scoring step can resume
    /// after an app restart and skip cards already evaluated.
    pub fn mark_card_skipped_in_onboarding(&mut self, card_id: Ulid) {
        self.onboarding_scoring_skipped.insert(card_id);
        self.touch();
    }

    pub fn is_card_skipped_in_onboarding(&self, card_id: &Ulid) -> bool {
        self.onboarding_scoring_skipped.contains(card_id)
    }

    pub fn onboarding_scoring_skipped(&self) -> &HashSet<Ulid> {
        &self.onboarding_scoring_skipped
    }

    /// Clears every "don't know" record collected during onboarding scoring.
    /// Called by [`crate::use_cases::CompleteOnboardingScoringUseCase`] when
    /// onboarding reaches its terminal state.
    pub fn clear_onboarding_scoring_skipped(&mut self) {
        if !self.onboarding_scoring_skipped.is_empty() {
            self.onboarding_scoring_skipped.clear();
            self.touch();
        }
    }

    pub fn is_word_known(&self, word: &str) -> WordKnowledge {
        let meaning = get_translation(word, self.native_language());

        let key = crate::domain::word_key(word);
        for study_card in self.knowledge_set().study_cards().values() {
            if let Card::Vocabulary(vocab_card) = study_card.card()
                && crate::domain::word_key(vocab_card.word().text()) == key
            {
                return WordKnowledge {
                    is_known: true,
                    meaning,
                };
            }
        }

        WordKnowledge {
            is_known: false,
            meaning,
        }
    }

    pub fn rate_card(
        &mut self,
        card_id: Ulid,
        rating: Rating,
        mode: RateMode,
        context: RatingContext,
    ) -> Result<(), OrigaError> {
        self.knowledge_set.rate_card(card_id, rating, mode, context)
    }

    /// Мини-оценка связки счётного суффикса: только память ячейки,
    /// мимо `rate_card`.
    pub fn rate_counter_binding(
        &mut self,
        card_id: ulid::Ulid,
        number: u8,
        rating: crate::domain::memory::Rating,
    ) -> Result<(), OrigaError> {
        self.knowledge_set
            .rate_counter_binding(card_id, number, rating)
    }

    pub fn mark_card_as_known(&mut self, card_id: Ulid) -> Result<(), OrigaError> {
        self.knowledge_set.mark_card_as_known(card_id)
    }

    /// Закрытие руки знакомства: сидирование первого ревью на 04:00 следующего учебного дня всем
    /// ещё новым картам руки + списание дневного лимита одной операцией.
    pub fn complete_acquaintance_hand(
        &mut self,
        card_ids: &[Ulid],
        first_due: DateTime<Utc>,
    ) -> Result<(), OrigaError> {
        self.knowledge_set
            .complete_acquaintance_hand(card_ids, first_due)
    }

    pub fn delete_card(&mut self, card_id: Ulid) -> Result<(), OrigaError> {
        self.knowledge_set.delete_card(card_id)
    }

    pub fn create_card(&mut self, card: Card) -> Result<StudyCard, OrigaError> {
        self.knowledge_set.create_card(card)
    }

    /// Opens the bulk-import bracket for imports that create thousands of
    /// cards (onboarding sets, Anki packs): until
    /// [`User::end_bulk_import`], uniqueness checks are index-backed and
    /// daily-stats recalculation is deferred, keeping the import linear
    /// instead of quadratic.
    pub(crate) fn begin_bulk_import(&mut self) {
        self.knowledge_set.begin_bulk_import();
    }

    /// Closes the bulk-import bracket opened by [`User::begin_bulk_import`]:
    /// recalculates the daily stats once for the whole batch.
    pub(crate) fn end_bulk_import(&mut self) {
        self.knowledge_set.end_bulk_import();
    }

    pub fn update_card_content(&mut self, card_id: Ulid, new_card: Card) -> Result<(), OrigaError> {
        self.knowledge_set.update_card_content(card_id, new_card)
    }

    pub fn cleanup_word_identity(&mut self) -> crate::domain::WordIdentityCleanupReport {
        self.knowledge_set.cleanup_word_identity()
    }

    pub fn create_companion_vocab_cards(&mut self, kanji_char: &str) -> Vec<StudyCard> {
        self.knowledge_set
            .create_companion_vocab_cards(kanji_char, &self.native_language)
    }

    pub fn score_content(&self, content: &str) -> Result<ScoreContentResult, OrigaError> {
        score_content::score_content(content, self.knowledge_set().study_cards())
    }

    pub fn toggle_favorite(&mut self, card_id: Ulid) -> Result<(), OrigaError> {
        self.knowledge_set.toggle_favorite(card_id)
    }

    pub fn recalculate_jlpt_progress(&mut self, content: &JlptContent) {
        use crate::domain::jlpt_progress::{CategoryCounts, ProgressUpdate};

        let mut learned = CategoryCounts::default();
        let mut projected = CategoryCounts::default();

        for study_card in self.knowledge_set.study_cards().values() {
            let memory = study_card.memory();
            let card = study_card.card();
            let levels = Self::card_levels(content, card);
            if levels.is_empty() {
                continue;
            }

            // `learned` counts cards stabilized past the known-card threshold.
            // `projected` counts cards in flight — `hard` or `in-progress`, but
            // explicitly NOT `learned` (otherwise `projected_percentage` would
            // double-count them and exceed 100%).
            // Суффиксы (uwuwu#2128, запись L-1) судятся по связкам: рейтинг ячейки не
            // трогает семантику карты, поэтому порог `is_known_card()`
            // применяется ко всем её связкам, а «в работе» — к любой не новой
            // ячейке. Остальные типы карт сохраняют прежнее правило.
            let (is_learned, is_in_flight) = match card {
                Card::Counter(counter) => {
                    let learned = counter.all_bindings_known();
                    (learned, counter.any_binding_in_flight() && !learned)
                },
                _ => {
                    let learned = memory.is_known_card();
                    (learned, !memory.is_new() && !learned)
                },
            };

            if !is_learned && !is_in_flight {
                continue;
            }

            // Pick the (learned, projected) bucket pair for this card type.
            // Phrase cards roll up under `words` — see domain/jlpt_content.rs.
            let (learned_map, projected_map) = match card {
                Card::Kanji(_) => (&mut learned.kanji, &mut projected.kanji),
                Card::Vocabulary(_) | Card::Phrase(_) | Card::Example(_) => {
                    (&mut learned.words, &mut projected.words)
                },
                Card::Grammar(_) => (&mut learned.grammar, &mut projected.grammar),
                // Счётные суффиксы — собственная категория прогресса
                // (issue #415): отдельная полоса на дашборде, вне общего
                // процента и carry-chain уровня.
                Card::Counter(_) => (&mut learned.counters, &mut projected.counters),
            };

            for level in levels {
                if is_learned {
                    *learned_map.entry(level).or_insert(0) += 1;
                } else {
                    *projected_map.entry(level).or_insert(0) += 1;
                }
            }
        }

        let total = CategoryCounts {
            kanji: Self::build_totals(&content.kanji_by_level),
            words: Self::build_word_totals(&content.words_by_level),
            grammar: Self::build_totals(&content.grammar_by_level),
            counters: Self::build_totals(&content.counters_by_level),
        };

        self.jlpt_progress.recalculate(ProgressUpdate {
            learned,
            projected,
            total,
        });
    }

    fn build_totals(
        content: &HashMap<JapaneseLevel, std::collections::HashSet<String>>,
    ) -> HashMap<JapaneseLevel, usize> {
        content
            .iter()
            .map(|(level, set)| (*level, set.len()))
            .collect()
    }

    /// Word totals count checked identities, not surfaces: 青 and 青い are
    /// one word and one slot of the level list.
    fn build_word_totals(
        content: &HashMap<JapaneseLevel, std::collections::HashSet<String>>,
    ) -> HashMap<JapaneseLevel, usize> {
        content
            .iter()
            .map(|(level, set)| {
                let distinct: std::collections::HashSet<&str> = set
                    .iter()
                    .map(|word| crate::domain::canonical_surface(word))
                    .collect();
                (*level, distinct.len())
            })
            .collect()
    }

    /// Levels a card counts in. A vocabulary card is counted in the first
    /// level of its own surface and in the first level of every other
    /// surface of its checked family; a surface that lies in several
    /// levels still contributes only its first one. `find_level` itself is
    /// unchanged: badges, sort keys and the lesson builder keep the old
    /// single-level lookup.
    ///
    /// Example cards are not counted here (master behaviour): one example
    /// per sentence would add its word to the level again, and `learned`
    /// would overtake the level total. The word slot belongs to the
    /// vocabulary card; the family gives it one slot, not one per example.
    fn card_levels(content: &JlptContent, card: &Card) -> Vec<JapaneseLevel> {
        let card_type = CardType::from(card);
        let content_key = card.content_key();
        let mut levels: Vec<JapaneseLevel> = Vec::new();
        if let Some(level) = content.find_level(&content_key, card_type) {
            levels.push(level);
        }
        if matches!(card, Card::Vocabulary(_)) {
            let key = crate::domain::word_key(&content_key);
            if let Some(level) = content.find_level(key.as_str(), card_type) {
                levels.push(level);
            }
            for variant in crate::domain::variants_of(key.as_str()) {
                if let Some(level) = content.find_level(variant, card_type) {
                    levels.push(level);
                }
            }
        }
        levels.sort_unstable();
        levels.dedup();
        levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::knowledge::{CounterBindingMemory, CounterCard};
    use crate::domain::memory::{Difficulty, MemoryState, Stability};
    use crate::domain::value_objects::Question;
    use crate::domain::{RateMode, VocabularyCard};

    fn create_test_vocab_card(word: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).unwrap(),
        ))
    }

    fn create_test_content_with_words(words: &[(&str, JapaneseLevel)]) -> JlptContent {
        let mut content = JlptContent::new();
        for (word, level) in words {
            content
                .words_by_level
                .entry(*level)
                .or_default()
                .insert(word.to_string());
        }
        content
    }

    fn create_test_content_with_counters(counters: &[(&str, JapaneseLevel)]) -> JlptContent {
        let mut content = JlptContent::new();
        for (suffix, level) in counters {
            content
                .counters_by_level
                .entry(*level)
                .or_default()
                .insert((*suffix).to_string());
        }
        content
    }

    /// Тестовая карта 本: реестр связок засеян, при `known = true` все
    /// ячейки переведены за порог `is_known_card()`. Семантика карты
    /// остаётся новой — именно то состояние, которое даёт оценка связки
    /// по контракту #415.
    fn create_test_counter_card(known: bool) -> CounterCard {
        crate::dictionary::counters::tests::init_test_counters();
        let mut counter = CounterCard::new("本");
        counter.ensure_registry_bindings();
        assert!(
            !counter.bindings().is_empty(),
            "precondition: registry must contain 本"
        );
        if known {
            counter.mark_all_bindings_known();
        }
        counter
    }

    #[test]
    fn user_new_creates_default_jlpt_progress() {
        let user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        assert_eq!(user.current_japanese_level(), JapaneseLevel::N5);
        assert_eq!(user.email(), "test@example.com");
        assert_eq!(user.username(), "test");
    }

    #[test]
    fn user_current_japanese_level_returns_from_progress() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let complete = crate::domain::jlpt_progress::LevelProgressDetail {
            kanji: crate::domain::jlpt_progress::CategoryProgress {
                learned: 100,
                projected: 0,
                total: 100,
            },
            words: crate::domain::jlpt_progress::CategoryProgress {
                learned: 100,
                projected: 0,
                total: 100,
            },
            grammar: crate::domain::jlpt_progress::CategoryProgress {
                learned: 100,
                projected: 0,
                total: 100,
            },
            counters: crate::domain::jlpt_progress::CategoryProgress::new(),
        };

        user.jlpt_progress.update_level(JapaneseLevel::N5, complete);
        assert_eq!(user.current_japanese_level(), JapaneseLevel::N4);
    }

    #[test]
    fn user_recalculate_jlpt_progress_counts_learned_cards() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let card1 = create_test_vocab_card("猫");
        let card2 = create_test_vocab_card("犬");
        let study_card1 = user.create_card(card1).unwrap();
        let _study_card2 = user.create_card(card2).unwrap();

        user.rate_card(
            *study_card1.card_id(),
            Rating::Easy,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*study_card1.card_id())
            .unwrap();

        let content =
            create_test_content_with_words(&[("猫", JapaneseLevel::N5), ("犬", JapaneseLevel::N5)]);

        user.recalculate_jlpt_progress(&content);

        let n5_progress = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5_progress.words.learned, 1);
        assert_eq!(n5_progress.words.total, 2);
    }

    #[test]
    fn user_recalculate_jlpt_progress_ignores_unknown_cards() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let card = create_test_vocab_card("猫");
        user.create_card(card).unwrap();

        let content = create_test_content_with_words(&[("猫", JapaneseLevel::N5)]);

        user.recalculate_jlpt_progress(&content);

        let n5_progress = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5_progress.words.learned, 0);
    }

    #[test]
    fn user_recalculate_jlpt_progress_handles_empty_content() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let card = create_test_vocab_card("猫");
        let study_card = user.create_card(card).unwrap();
        user.rate_card(
            *study_card.card_id(),
            Rating::Easy,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

        let content = JlptContent::new();
        user.recalculate_jlpt_progress(&content);

        let n5_progress = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5_progress.words.learned, 0);
        assert_eq!(n5_progress.words.total, 0);
    }

    #[test]
    fn user_recalculate_jlpt_progress_separates_learned_from_in_flight() {
        // Arrange — three N5 word cards: one untouched (new), one marked known,
        // one rated once (in-progress). projected must contain ONLY the
        // in-progress card; learned must NOT be double-counted into projected.
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let new_card = create_test_vocab_card("本");
        let known_card = create_test_vocab_card("猫");
        let in_progress_card = create_test_vocab_card("犬");

        // `new_card` is intentionally left untouched — it is the control for
        // "brand-new card contributes to neither learned nor projected".
        let _ = user.create_card(new_card).unwrap();
        let known_id = user.create_card(known_card).unwrap();
        let in_progress_id = user.create_card(in_progress_card).unwrap();

        user.knowledge_set_mut()
            .mark_card_as_known(*known_id.card_id())
            .unwrap();
        user.rate_card(
            *in_progress_id.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

        let content = create_test_content_with_words(&[
            ("本", JapaneseLevel::N5),
            ("猫", JapaneseLevel::N5),
            ("犬", JapaneseLevel::N5),
        ]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert — learned = 1, projected = 1 (in-progress only, no double count)
        let n5_progress = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5_progress.words.learned, 1, "only 猫 is known");
        assert_eq!(n5_progress.words.projected, 1, "only 犬 is in-flight");
        assert_eq!(n5_progress.words.total, 3);
        // projected_percentage = (learned + projected) / total = 2/3
        assert!(
            (n5_progress.words.projected_percentage() - 66.6667).abs() < 0.01,
            "projected_percentage must be (learned + projected) / total, got {}",
            n5_progress.words.projected_percentage()
        );
        assert!(n5_progress.words.projected_percentage() <= 100.0);
    }

    /// issue #2128: числитель полосы суффиксов должен расти от памяти
    /// связок, а не только от семантики карты. До правки тест красный:
    /// рейтинг связки не трогает семантику, поэтому `learned` остаётся 0.
    #[test]
    fn user_recalculate_jlpt_progress_counts_counter_with_all_bindings_known() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        // Arrange — суффикс с засеянными и известными связками; семантика
        // карты остаётся новой, как после оценки ячеек.
        let card = user
            .create_card(Card::Counter(create_test_counter_card(true)))
            .unwrap();
        assert!(
            user.knowledge_set()
                .study_cards()
                .get(card.card_id())
                .is_some_and(|study| study.memory().is_new()),
            "precondition: семантика карты остаётся новой"
        );

        // Act — пересчёт прогресса по контенту с одним суффиксом.
        let content = create_test_content_with_counters(&[("本", JapaneseLevel::N5)]);
        user.recalculate_jlpt_progress(&content);

        // Assert — все связки известны: числитель растёт, «в работе» пусто,
        // общий процент категорий не задет.
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(
            n5.counters.learned, 1,
            "все связки известны — суффикс изучен"
        );
        assert_eq!(n5.counters.projected, 0);
        assert_eq!(n5.counters.total, 1);
        assert_eq!(
            n5.overall_percentage(),
            0.0,
            "суффиксы не входят в общий процент"
        );
    }

    /// Отрицательный контроль: одна несидированная ячейка среди известных
    /// удерживает суффикс вне числителя, но переводит его «в работу».
    #[test]
    fn user_recalculate_jlpt_progress_keeps_partially_known_counter_out_of_learned() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        // Arrange — десять известных ячеек и одна новая вместо известной.
        let mut counter = create_test_counter_card(true);
        let number = counter.bindings()[0].number();
        counter.bindings_mut()[0] = CounterBindingMemory::new(number);
        user.create_card(Card::Counter(counter)).unwrap();

        // Act — пересчёт после частичной обученности связок.
        let content = create_test_content_with_counters(&[("本", JapaneseLevel::N5)]);
        user.recalculate_jlpt_progress(&content);

        // Assert — не все ячейки известны: суффикс остаётся только «в работе».
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.counters.learned, 0);
        assert_eq!(n5.counters.projected, 1);
    }

    /// Строгость L-1: известная семантика карты сама по себе НЕ делает
    /// суффикс изученным, пока Known не все ячейки. Закрывает откат к
    /// `memory.is_known_card() || counter.all_bindings_known()`.
    #[test]
    fn user_recalculate_jlpt_progress_requires_all_bindings_even_when_card_is_known() {
        // Arrange — семантика выше порога, одна ячейка остаётся новой.
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let mut counter = create_test_counter_card(true);
        let number = counter.bindings()[0].number();
        counter.bindings_mut()[0] = CounterBindingMemory::new(number);
        let card = user.create_card(Card::Counter(counter)).unwrap();
        let study = user
            .knowledge_set_mut()
            .study_cards_mut_for_test()
            .get_mut(card.card_id())
            .unwrap();
        let known = MemoryState::new(
            Stability::new(22.0).unwrap(),
            Difficulty::new(3.0).unwrap(),
            Utc::now() - chrono::Duration::days(1),
        );
        study.apply_review(known, Rating::Easy);
        assert!(
            study.memory().is_known_card(),
            "precondition: семантика карты известна"
        );

        // Act — пересчёт с известной семантикой и неполными связками.
        let content = create_test_content_with_counters(&[("本", JapaneseLevel::N5)]);
        user.recalculate_jlpt_progress(&content);

        // Assert — строгое правило L-1: суффикс не в числителе.
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(
            n5.counters.learned, 0,
            "известная семантика не заменяет все известные связки"
        );
        assert_eq!(n5.counters.projected, 1);
    }

    /// Сирота (число, удалённое из реестра) считается обычной ячейкой:
    /// новая сирота среди известных держит суффикс вне числителя.
    #[test]
    fn user_recalculate_jlpt_progress_counts_orphan_binding_as_a_cell() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        // Arrange — все ячейки реестра известны, но одна заменена новой
        // сиротой (числа нет в реестре).
        let mut counter = create_test_counter_card(true);
        counter.bindings_mut()[0] = CounterBindingMemory::new(99);
        user.create_card(Card::Counter(counter)).unwrap();

        // Act — пересчёт прогресса.
        let content = create_test_content_with_counters(&[("本", JapaneseLevel::N5)]);
        user.recalculate_jlpt_progress(&content);

        // Assert — сирота — обычная ячейка: суффикс остаётся «в работе».
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.counters.learned, 0, "сирота учтена в предикате");
        assert_eq!(n5.counters.projected, 1);
    }

    /// Корзины: все ячейки новы — суффикс нет ни в одной корзине; одна
    /// оценённая ячейка — только `projected`.
    #[test]
    fn user_recalculate_jlpt_progress_uses_binding_state_for_counter_buckets() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        // Arrange — суффикс со всеми новыми связками.
        let card = user
            .create_card(Card::Counter(create_test_counter_card(false)))
            .unwrap();
        let content = create_test_content_with_counters(&[("本", JapaneseLevel::N5)]);

        // Act 1 — пересчёт до оценок.
        user.recalculate_jlpt_progress(&content);
        // Assert 1 — новые связки не попадают ни в одну корзину.
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.counters.learned, 0);
        assert_eq!(n5.counters.projected, 0, "новые связки — не «в работе»");

        // Act 2 — одна успешная оценка связки и повторный пересчёт.
        let number = match user.knowledge_set().study_cards()[card.card_id()].card() {
            Card::Counter(counter) => counter.bindings()[0].number(),
            _ => panic!("precondition: counter card"),
        };
        user.rate_counter_binding(*card.card_id(), number, Rating::Good)
            .unwrap();
        user.recalculate_jlpt_progress(&content);

        // Assert 2 — оценённая ячейка переводит суффикс в «работу»,
        // но не в числитель.
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.counters.learned, 0);
        assert_eq!(
            n5.counters.projected, 1,
            "одна оценённая связка — «в работе»"
        );
    }

    /// Пустой набор связок не изучен и не «в работе».
    #[test]
    fn user_recalculate_jlpt_progress_ignores_counter_without_bindings() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        // Arrange — карта суффикса без засеянных связок.
        crate::dictionary::counters::tests::init_test_counters();
        user.create_card(Card::Counter(CounterCard::new("本")))
            .unwrap();

        // Act — пересчёт прогресса.
        let content = create_test_content_with_counters(&[("本", JapaneseLevel::N5)]);
        user.recalculate_jlpt_progress(&content);

        // Assert — пустой набор не изучен и не «в работе».
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.counters.learned, 0);
        assert_eq!(n5.counters.projected, 0);
    }

    /// Положительный контроль: «Знаю» сидирует все связки, числитель
    /// растёт по-прежнему (путь не переписан).
    #[test]
    fn user_recalculate_jlpt_progress_keeps_mark_as_known_counter_learned() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        // Arrange — суффикс с новыми связками.
        let card = user
            .create_card(Card::Counter(create_test_counter_card(false)))
            .unwrap();

        // Act — «Знаю» сидирует все связки, затем пересчёт.
        user.mark_card_as_known(*card.card_id()).unwrap();
        let content = create_test_content_with_counters(&[("本", JapaneseLevel::N5)]);
        user.recalculate_jlpt_progress(&content);

        // Assert — числитель растёт по-прежнему, «в работе» пусто.
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.counters.learned, 1);
        assert_eq!(n5.counters.projected, 0);
    }

    #[test]
    fn user_mark_set_as_imported_adds_to_set() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        assert!(!user.is_set_imported("set-123"));

        user.mark_set_as_imported("set-123".to_string());

        assert!(user.is_set_imported("set-123"));
        assert!(user.imported_sets().contains("set-123"));
    }

    #[test]
    fn user_is_set_imported_returns_true_for_imported() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        user.mark_set_as_imported("set-abc".to_string());

        assert!(user.is_set_imported("set-abc"));
    }

    #[test]
    fn user_is_set_imported_returns_false_for_not_imported() {
        let user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        assert!(!user.is_set_imported("set-xyz"));
        assert!(!user.is_set_imported("nonexistent-set"));
    }

    #[test]
    fn user_merge_merges_imported_sets() {
        let mut user1 = User::new(
            "user1@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        user1.mark_set_as_imported("set-1".to_string());

        let mut user2 = User::new(
            "user2@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        user2.mark_set_as_imported("set-2".to_string());
        user2.mark_set_as_imported("set-3".to_string());

        user1.merge(&user2);

        assert!(user1.is_set_imported("set-1"));
        assert!(user1.is_set_imported("set-2"));
        assert!(user1.is_set_imported("set-3"));
        assert_eq!(user1.imported_sets().len(), 3);
    }

    /// Regression guard for the cross-device onboarding-repeat bug: a user
    /// who completed/skipped onboarding on device 1 has the sentinel inside
    /// `imported_sets`. When device 2 merges the remote record into its
    /// (empty) local record, the sentinel MUST survive so
    /// `is_onboarding_completed()` stays true — otherwise onboarding is
    /// shown again on the new device.
    #[test]
    fn user_merge_preserves_onboarding_completed_sentinel() {
        // Device 1 — finished onboarding (skip path writes SKIPPED, finish
        // path writes COMPLETED; both must survive merge).
        let mut device1 = User::new("d1@example.com".to_string(), NativeLanguage::Russian, None);
        device1.mark_set_as_imported("jlpt_n5".to_string());
        device1.mark_set_as_imported(ONBOARDING_SKIPPED_KEY.to_string());

        // Device 2 — fresh local user (no imported sets yet).
        let mut device2 = User::new("d1@example.com".to_string(), NativeLanguage::Russian, None);

        // merge_current_user flow: local.merge(&remote).
        device2.merge(&device1);

        assert!(
            device2.is_onboarding_completed(),
            "after merging a remote user with ONBOARDING_SKIPPED_KEY, \
             is_onboarding_completed() must be true — a false here is the \
             cross-device onboarding-repeat regression"
        );
        assert!(device2.is_set_imported(ONBOARDING_SKIPPED_KEY));
        assert!(device2.is_set_imported("jlpt_n5"));

        // Also cover the COMPLETED sentinel (finish path).
        let mut device1b = User::new("d1b@example.com".to_string(), NativeLanguage::Russian, None);
        device1b.mark_onboarding_completed();
        let mut device2b = User::new("d1b@example.com".to_string(), NativeLanguage::Russian, None);
        device2b.merge(&device1b);
        assert!(
            device2b.is_onboarding_completed(),
            "after merging a remote user with ONBOARDING_COMPLETED_KEY, \
             is_onboarding_completed() must be true"
        );
    }

    #[test]
    fn user_merge_takes_identity_from_remote() {
        // Remote is the source of truth for identity. A local user created with
        // a random ULID must adopt the remote id on merge so that subsequent
        // saves are attributed to the correct canonical user across devices.
        let mut local = User::new(
            "local@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let local_random_id = local.id();
        assert_ne!(local_random_id, Ulid::nil());

        let remote_id = Ulid::from_bytes([
            0x01, 0x67, 0x4f, 0x3a, 0x4e, 0x32, 0xdf, 0x41, 0x8c, 0x6b, 0x27, 0x4e, 0x73, 0x91,
            0x5f, 0xce,
        ]);
        let remote = User::from_row(
            remote_id,
            "remote@example.com".to_string(),
            "remote".to_string(),
            JlptProgress::new(),
            NativeLanguage::Russian,
            None,
            KnowledgeSet::new(),
            Utc::now(),
            HashSet::new(),
            DailyLoad::default(),
            0,
        );

        local.merge(&remote);

        assert_eq!(local.id(), remote_id);
        assert_ne!(local.id(), local_random_id);
        assert_ne!(local.id(), Ulid::nil());
    }

    #[test]
    fn user_merge_does_not_adopt_nil_remote_id() {
        // Regression guard for the nil-identity bug: a remote row whose id
        // failed to decode (nil) must not poison the local id. Otherwise the
        // "remote is source of truth" rule would re-introduce the cross-device
        // sync corruption that merge is meant to fix.
        let mut local = User::new(
            "local@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let local_id_before = local.id();
        assert_ne!(local_id_before, Ulid::nil());

        let nil_remote = User::from_row(
            Ulid::nil(),
            "remote@example.com".to_string(),
            "remote".to_string(),
            JlptProgress::new(),
            NativeLanguage::Russian,
            None,
            KnowledgeSet::new(),
            Utc::now(),
            HashSet::new(),
            DailyLoad::default(),
            0,
        );

        local.merge(&nil_remote);

        assert_eq!(local.id(), local_id_before);
        assert_ne!(local.id(), Ulid::nil());
        // Non-identity fields are still merged.
        assert_eq!(local.email(), "remote@example.com");
    }

    #[test]
    fn user_merge_preserves_jlpt_progress() {
        // Arrange
        let mut user1 = User::new(
            "user1@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let mut user2 = User::new(
            "user2@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let complete = crate::domain::jlpt_progress::LevelProgressDetail {
            kanji: crate::domain::jlpt_progress::CategoryProgress {
                learned: 100,
                projected: 0,
                total: 100,
            },
            words: crate::domain::jlpt_progress::CategoryProgress {
                learned: 100,
                projected: 0,
                total: 100,
            },
            grammar: crate::domain::jlpt_progress::CategoryProgress {
                learned: 100,
                projected: 0,
                total: 100,
            },
            counters: crate::domain::jlpt_progress::CategoryProgress::new(),
        };
        user2
            .jlpt_progress
            .update_level(JapaneseLevel::N5, complete);

        let progress_before = user1.jlpt_progress().clone();

        // Act
        user1.merge(&user2);

        // Assert
        assert_eq!(user1.jlpt_progress(), &progress_before);
        assert_eq!(user1.current_japanese_level(), JapaneseLevel::N5);
    }

    #[test]
    fn user_is_word_known_returns_correct_knowledge() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let word = "猫";
        let knowledge_before = user.is_word_known(word);
        assert!(!knowledge_before.is_known);

        let card = create_test_vocab_card(word);
        user.create_card(card).unwrap();

        let knowledge_after = user.is_word_known(word);
        assert!(knowledge_after.is_known);
    }

    #[test]
    fn user_rate_card_nonexistent_returns_card_not_found() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let nonexistent_id = Ulid::new();

        // Act
        let result = user.rate_card(
            nonexistent_id,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        );

        // Assert
        assert!(matches!(result, Err(OrigaError::CardNotFound { .. })));
        if let Err(OrigaError::CardNotFound { card_id }) = result {
            assert_eq!(card_id, nonexistent_id);
        }
    }

    #[test]
    fn user_delete_card_nonexistent_returns_card_not_found() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let nonexistent_id = Ulid::new();

        // Act
        let result = user.delete_card(nonexistent_id);

        // Assert
        assert!(matches!(result, Err(OrigaError::CardNotFound { .. })));
        if let Err(OrigaError::CardNotFound { card_id }) = result {
            assert_eq!(card_id, nonexistent_id);
        }
    }

    #[test]
    fn user_create_card_duplicate_returns_duplicate_card() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let word = "猫";
        let card1 = create_test_vocab_card(word);
        let card2 = create_test_vocab_card(word);

        // Act
        let result1 = user.create_card(card1);
        let result2 = user.create_card(card2);

        // Assert
        assert!(result1.is_ok());
        assert!(matches!(result2, Err(OrigaError::DuplicateCard { .. })));
        if let Err(OrigaError::DuplicateCard { question }) = result2 {
            assert_eq!(question, word);
        }
    }

    #[test]
    fn user_toggle_favorite_nonexistent_returns_card_not_found() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let nonexistent_id = Ulid::new();

        // Act
        let result = user.toggle_favorite(nonexistent_id);

        // Assert
        assert!(matches!(result, Err(OrigaError::CardNotFound { .. })));
        if let Err(OrigaError::CardNotFound { card_id }) = result {
            assert_eq!(card_id, nonexistent_id);
        }
    }

    #[test]
    fn user_rate_card_after_delete_returns_card_not_found() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let card = create_test_vocab_card("猫");
        let study_card = user.create_card(card).unwrap();
        let card_id = *study_card.card_id();

        // Act
        user.delete_card(card_id).unwrap();
        let result = user.rate_card(
            card_id,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        );

        // Assert
        assert!(matches!(result, Err(OrigaError::CardNotFound { .. })));
    }

    #[test]
    fn user_jlpt_progress_recalculates_after_knowledge_changes() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        let card = create_test_vocab_card("猫");
        let study_card = user.create_card(card).unwrap();
        let card_id = *study_card.card_id();

        let content = create_test_content_with_words(&[("猫", JapaneseLevel::N5)]);

        // Before learning: progress should be 0
        user.recalculate_jlpt_progress(&content);
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.words.learned, 0);
        assert_eq!(n5.words.total, 1);

        // Rate and mark as known
        user.rate_card(
            card_id,
            Rating::Easy,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(card_id)
            .unwrap();

        // After learning: progress should reflect the known card
        user.recalculate_jlpt_progress(&content);
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.words.learned, 1);
        assert_eq!(n5.words.total, 1);
        assert!(n5.words.percentage() > 0.0);
    }

    #[test]
    fn new_user_has_empty_onboarding_scoring_skipped() {
        let user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        assert!(user.onboarding_scoring_skipped().is_empty());
        assert!(!user.is_onboarding_completed());
    }

    #[test]
    fn mark_card_skipped_in_onboarding_adds_to_set() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let card_id = Ulid::new();

        user.mark_card_skipped_in_onboarding(card_id);

        assert!(user.is_card_skipped_in_onboarding(&card_id));
        assert_eq!(user.onboarding_scoring_skipped().len(), 1);
    }

    #[test]
    fn mark_card_skipped_in_onboarding_is_idempotent() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let card_id = Ulid::new();

        user.mark_card_skipped_in_onboarding(card_id);
        user.mark_card_skipped_in_onboarding(card_id);

        assert_eq!(user.onboarding_scoring_skipped().len(), 1);
    }

    #[test]
    fn is_card_skipped_in_onboarding_returns_false_for_unknown_id() {
        let user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        assert!(!user.is_card_skipped_in_onboarding(&Ulid::new()));
    }

    #[test]
    fn clear_onboarding_scoring_skipped_empties_set() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        user.mark_card_skipped_in_onboarding(Ulid::new());
        user.mark_card_skipped_in_onboarding(Ulid::new());

        user.clear_onboarding_scoring_skipped();

        assert!(user.onboarding_scoring_skipped().is_empty());
    }

    #[test]
    fn mark_onboarding_completed_makes_is_completed_true() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );

        user.mark_onboarding_completed();

        assert!(user.is_onboarding_completed());
    }

    #[test]
    fn is_onboarding_completed_returns_true_for_legacy_skipped_marker() {
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        user.mark_set_as_imported(ONBOARDING_SKIPPED_KEY.to_string());

        assert!(user.is_onboarding_completed());
    }

    #[test]
    fn user_deserializes_old_json_without_skipped_field() {
        // Arrange — simulate a legacy User payload that predates the
        // onboarding_scoring_skipped field by serializing a current user and
        // then stripping the field from the JSON.
        let user = User::new(
            "legacy@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let mut json = serde_json::to_value(&user).expect("serialize user");
        let obj = json
            .as_object_mut()
            .expect("User must serialize to a JSON object");
        assert!(
            obj.remove("onboarding_scoring_skipped").is_some(),
            "precondition: field exists in current serialization"
        );

        // Act
        let deserialized: User = serde_json::from_value(json)
            .expect("legacy JSON without skipped field must deserialize");

        // Assert
        assert_eq!(deserialized.email(), "legacy@example.com");
        assert!(deserialized.onboarding_scoring_skipped().is_empty());
    }
    #[test]
    fn is_word_known_recognizes_a_canonical_spelling_of_a_stored_variant() {
        // Arrange
        let mut user = User::new("m@e.st".to_string(), NativeLanguage::Russian, None);
        let card = Card::Vocabulary(VocabularyCard::new(
            crate::domain::value_objects::Question::new("祭り".to_string()).unwrap(),
        ));
        user.knowledge_set_mut()
            .study_cards_mut_for_test()
            .insert(Ulid::new(), crate::domain::StudyCard::new(card));

        // Act
        let known = user.is_word_known("祭");

        // Assert
        assert!(known.is_known, "checked key must make the alias known");
    }

    /// Узкое правило прогресса: карта под канонической поверхностью
    /// засчитывается и в уровень основы семейства.
    #[test]
    fn card_under_a_canonical_surface_counts_in_every_family_level() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let study_card = user.create_card(create_test_vocab_card("弱い")).unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*study_card.card_id())
            .unwrap();
        let content = create_test_content_with_words(&[
            ("弱い", JapaneseLevel::N5),
            ("弱", JapaneseLevel::N1),
        ]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        let n1 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N1)
            .unwrap();
        assert_eq!(n5.words.learned, 1, "canonical surface level");
        assert_eq!(n1.words.learned, 1, "base surface level of the family");
    }

    /// Основа, заведённая «как набрано», засчитывается и в уровень канона.
    #[test]
    fn card_under_a_base_surface_counts_in_the_canonical_level() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let study_card = user.create_card(create_test_vocab_card("高")).unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*study_card.card_id())
            .unwrap();
        let content = create_test_content_with_words(&[
            ("高", JapaneseLevel::N1),
            ("高い", JapaneseLevel::N5),
        ]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        let n1 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N1)
            .unwrap();
        assert_eq!(n5.words.learned, 1, "canonical level of the family");
        assert_eq!(n1.words.learned, 1, "own surface level");
    }

    /// Вариант из старой таблицы (唄 → 歌) считается в уровне канона, хотя
    /// собственной поверхности в списках нет.
    #[test]
    fn card_under_a_legacy_variant_counts_in_the_canonical_level() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let study_card = user.create_card(create_test_vocab_card("唄")).unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*study_card.card_id())
            .unwrap();
        let content = create_test_content_with_words(&[("歌", JapaneseLevel::N5)]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.words.learned, 1);
    }

    /// Поверхность, лежащая в двух уровнях, даёт только первый: 一 в N5 и
    /// N3 считается один раз, в N5.
    #[test]
    fn card_surface_in_several_levels_counts_in_the_first_level_only() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let study_card = user.create_card(create_test_vocab_card("一")).unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*study_card.card_id())
            .unwrap();
        let content =
            create_test_content_with_words(&[("一", JapaneseLevel::N5), ("一", JapaneseLevel::N3)]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        let n3 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N3)
            .unwrap();
        assert_eq!(n5.words.learned, 1);
        assert_eq!(n3.words.learned, 0, "later level of the same surface");
    }

    /// `projected` считает те же уровни, что и `learned`.
    #[test]
    fn projected_counts_the_same_family_levels() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let study_card = user.create_card(create_test_vocab_card("酸い")).unwrap();
        user.rate_card(
            *study_card.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
        let content = create_test_content_with_words(&[("酸", JapaneseLevel::N1)]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n1 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N1)
            .unwrap();
        assert_eq!(n1.words.projected, 1);
        assert_eq!(n1.words.learned, 0);
    }

    /// Тотал уровня считает идентичности, а не поверхности: 青 и 青い —
    /// один слот списка.
    #[test]
    fn word_totals_count_checked_identities() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let content = create_test_content_with_words(&[
            ("青", JapaneseLevel::N5),
            ("青い", JapaneseLevel::N5),
            ("犬", JapaneseLevel::N5),
        ]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.words.total, 2);
    }

    /// Пример-карты не дают слову уровень: несколько примеров одного
    /// слова не должны накачивать `learned` выше тотала уровня.
    #[test]
    fn example_cards_do_not_add_word_levels() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        for sentence_id in 1..=3 {
            let study_card = user
                .create_card(Card::Example(crate::domain::ExampleCard::new(
                    "猫",
                    sentence_id,
                )))
                .unwrap();
            user.knowledge_set_mut()
                .mark_card_as_known(*study_card.card_id())
                .unwrap();
        }
        let content = create_test_content_with_words(&[("猫", JapaneseLevel::N5)]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        assert_eq!(n5.words.learned, 0, "examples are not word slots");
        assert_eq!(n5.words.total, 1);
    }

    /// Словарная карта семьи и её пример дают уровню одну единицу: пример
    /// не второй счёт, семья — один слот в каждом своём уровне.
    #[test]
    fn family_word_and_its_example_count_once_in_a_level() {
        // Arrange
        let mut user = User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let vocab = user.create_card(create_test_vocab_card("弱い")).unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*vocab.card_id())
            .unwrap();
        let example = user
            .create_card(Card::Example(crate::domain::ExampleCard::new("弱い", 7)))
            .unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*example.card_id())
            .unwrap();
        let content = create_test_content_with_words(&[
            ("弱い", JapaneseLevel::N5),
            ("弱", JapaneseLevel::N1),
        ]);

        // Act
        user.recalculate_jlpt_progress(&content);

        // Assert
        let n5 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap();
        let n1 = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N1)
            .unwrap();
        assert_eq!(n5.words.learned, 1, "the family has one slot in N5");
        assert_eq!(n5.words.total, 1);
        assert_eq!(n1.words.learned, 1, "and one slot in N1");
        assert_eq!(n1.words.total, 1);
    }
}

#[cfg(test)]
mod daily_budget_tests {
    use super::*;
    use crate::domain::knowledge::{Card, VocabularyCard};
    use crate::domain::value_objects::Question;

    fn vocab(word: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).unwrap(),
        ))
    }

    #[test]
    fn daily_new_remaining_spend_limited_to_budget() {
        use crate::domain::DailyBudget;
        let mut user = User::new("a@b.c".to_string(), NativeLanguage::English, None);
        user.set_daily_load(crate::domain::DailyLoad::Light);
        let budget = DailyBudget::from_load(crate::domain::DailyLoad::Light).new_cards_per_day();
        assert_eq!(user.daily_new_remaining(), budget, "nothing studied yet");

        let id = *user.create_card(vocab("あ")).unwrap().card_id();
        user.rate_card(
            id,
            crate::domain::Rating::Good,
            crate::domain::RateMode::StandardLesson,
            crate::domain::RatingContext::Explicit,
        )
        .unwrap();
        assert_eq!(user.daily_new_remaining(), budget - 1, "one new card spent");
    }
}
