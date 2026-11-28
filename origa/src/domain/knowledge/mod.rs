mod card;
mod counter;
mod daily_history;
mod empty_diagnosis;
mod example_card;
mod example_companions;
mod grammar;
mod insights_log;
mod kanji;
mod kanji_companions;
pub mod lesson;
mod lesson_builder;
mod phrase;
mod stats_tracker;
mod stats_updater;
#[cfg(test)]
mod tests;
pub mod vocabulary;
mod word_identity;
mod word_identity_aliases;
mod word_identity_key;

use card::ImportDedupKey;
pub use card::{Card, CardType, StudyCard};
pub use counter::{CounterBindingMemory, CounterCard};
#[cfg(test)]
pub(crate) use daily_history::DailyStatsUpdate;
pub use daily_history::{DailyHistoryItem, estimate_completion_date};
pub use empty_diagnosis::{LessonEmptyDiagnosis, diagnose_empty_lesson};
pub use example_card::ExampleCard;
pub use grammar::GrammarRuleCard;
pub use insights_log::InsightsLog;
pub use kanji::{ExampleKanjiWord, KanjiCard};
pub use lesson::{
    CounterBindingItem, GrammarInfo, GrammarQuizCard, LessonCard, LessonCardView, LessonData,
    LessonViewGenerator, MultiQuizResult, QuizCard, QuizMode, QuizOption, YesNoCard,
};
pub use lesson_builder::{MAX_LESSON_SIZE, NewCardPolicy};
pub(crate) use lesson_builder::{distribute_new_cards, jlpt_sort_key};
pub use phrase::PhraseCard;
pub use stats_tracker::StatsTracker;
pub use vocabulary::{VocabularyCard, install_precompute_for_cards};
pub use word_identity::{
    WordIdentityCleanupReport, WordIdentityScanGroup, WordIdentityScanReport, scan_duplicate_cards,
};
pub use word_identity_key::{WORD_ALIASES, WORD_CANDIDATES, WordKey, word_key};

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ulid::Ulid;

use chrono::Utc;

use crate::dictionary::kanji::get_kanji_info;
use crate::domain::{
    DailyBudget, JapaneseLevel, JlptContent, NativeLanguage, OrigaError, RateMode, Rating,
    RatingContext, local_day, srs::rate_memory,
};

pub(crate) const MAX_COMPANION_WORDS: usize = 3;

/// Collects the surface form of every vocabulary card whose memory state
/// qualifies as known. `include_in_progress` widens the predicate to also
/// accept in-progress cards (soft filter used by tail-phrase eligibility and
/// phrase seeding); pass `false` for the strict known-only view.
pub(crate) fn collect_known_vocabulary_words<'a, I>(
    cards: I,
    include_in_progress: bool,
) -> HashSet<String>
where
    I: IntoIterator<Item = &'a StudyCard>,
{
    cards
        .into_iter()
        .filter_map(|sc| match sc.card() {
            Card::Vocabulary(vocab) => {
                let known = sc.memory().is_known_card()
                    || (include_in_progress && sc.memory().is_in_progress());
                known.then(|| vocab.word().text().to_string())
            },
            _ => None,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnowledgeSet {
    #[serde(deserialize_with = "deserialize_study_cards")]
    study_cards: HashMap<Ulid, StudyCard>,
    #[serde(default)]
    deleted_cards: HashSet<Ulid>,
    // Words of deleted Vocabulary cards. Consulted ONLY by
    // `create_companion_vocab_cards` so a word the user dismissed is never
    // auto-(re)introduced as a kanji companion on the next migration run.
    // Manual `create_card` always succeeds (it does not consult this set) and
    // evicts the word, so a dismissed word can still be re-added by hand.
    #[serde(default)]
    deleted_companion_words: HashSet<String>,
    #[serde(flatten)]
    stats: StatsTracker,
    /// Агрегаты точности для панелей-инсайтов (#749): константные бакеты,
    /// не растут со временем. `default` — back-compat со старыми данными.
    #[serde(default)]
    insights: InsightsLog,
    // Transient bulk-import dedup index (see `begin_bulk_import`): never
    // serialized, rebuilt from `study_cards` when a bulk import starts, and
    // always `None` outside an import batch.
    #[serde(skip)]
    import_dedup_index: Option<ImportDedupIndex>,
}

/// Dedup index maintained while a bulk import is active. Exact keys reject
/// identical surfaces; word keys reject a variant when a card with the same
/// checked key exists. A canonical surface is always allowed next to a
/// historical variant — the startup cleanup merges the pair later.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct ImportDedupIndex {
    exact: HashSet<ImportDedupKey>,
    word_keys: HashSet<String>,
}

impl ImportDedupIndex {
    fn from_cards<'a>(cards: impl Iterator<Item = &'a Card>) -> Self {
        let mut index = Self::default();
        for card in cards {
            index.insert(card);
        }
        index
    }

    fn insert(&mut self, card: &Card) {
        self.exact.insert(ImportDedupKey::new(card));
        if let Card::Vocabulary(vocab) = card {
            self.word_keys
                .insert(word_key(vocab.word().text()).as_str().to_string());
        }
    }

    fn remove(&mut self, card: &Card) {
        self.exact.remove(&ImportDedupKey::new(card));
        if let Card::Vocabulary(vocab) = card {
            self.word_keys
                .remove(word_key(vocab.word().text()).as_str());
        }
    }

    fn rejects(&self, card: &Card) -> bool {
        if self.exact.contains(&ImportDedupKey::new(card)) {
            return true;
        }
        if let Card::Vocabulary(vocab) = card {
            let key = word_key(vocab.word().text());
            if !key.is_canonical_surface(vocab.word().text())
                && self.word_keys.contains(key.as_str())
            {
                return true;
            }
        }
        false
    }
}

fn deserialize_study_cards<'de, D>(deserializer: D) -> Result<HashMap<Ulid, StudyCard>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct StudyCardsVisitor;

    impl<'de> serde::de::Visitor<'de> for StudyCardsVisitor {
        type Value = HashMap<Ulid, StudyCard>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(f, "a map of study cards")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut result = HashMap::new();
            while let Some(key) = map.next_key::<Ulid>()? {
                match map.next_value::<StudyCard>() {
                    Ok(value) => {
                        result.insert(key, value);
                    },
                    Err(e) => {
                        tracing::warn!("Skipping study card {}: {}", key, e);
                    },
                }
            }
            Ok(result)
        }
    }

    deserializer.deserialize_map(StudyCardsVisitor)
}

impl Default for KnowledgeSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Guard словарного аудита: слово, удалённое из популярных списков
/// (`removed_popular_words.rs`), компаньоном не создаётся ни в одном
/// пайплайне (онбординг, ручное добавление кандзи, sets). Заменяет guard
/// удалённой стартовой миграции.
pub(crate) fn is_removed_companion_word(word: &str) -> bool {
    crate::dictionary::removed_popular_words::REMOVED_POPULAR_WORDS.contains(&word)
}

impl KnowledgeSet {
    pub fn new() -> Self {
        Self {
            study_cards: HashMap::new(),
            deleted_cards: HashSet::new(),
            deleted_companion_words: HashSet::new(),
            stats: StatsTracker::new(),
            insights: InsightsLog::default(),
            import_dedup_index: None,
        }
    }

    pub fn merge(&mut self, new_values: &KnowledgeSet) {
        // Merge is a sync path, never a bulk import: drop any active dedup
        // index so `create_card` falls back to the linear uniqueness scan
        // (merge itself validates uniqueness per card below).
        self.import_dedup_index = None;

        for deleted_id in &new_values.deleted_cards {
            self.study_cards.remove(deleted_id);
            self.deleted_cards.insert(*deleted_id);
        }

        // Union the dismissed-companion blocklist so post-sync auto-creation is
        // suppressed consistently across devices. Existing study cards are NOT
        // evicted: a legitimately user-created card for a blocklisted word on
        // the remote must survive the merge.
        self.deleted_companion_words
            .extend(new_values.deleted_companion_words.iter().cloned());

        for (id, study_card) in &new_values.study_cards {
            if self.deleted_cards.contains(id) {
                continue;
            }

            if let Some(existing_card) = self.study_cards.get_mut(id) {
                existing_card.merge(study_card);
            } else if self.validate_unique_card(study_card.card()).is_ok() {
                self.study_cards.insert(*id, study_card.clone());
            }
        }

        self.stats.merge(&new_values.stats);
        self.insights.merge(&new_values.insights);
        // Key collisions from a remote device are resolved by the same
        // deterministic winner as the startup cleanup, so no side wins by
        // merge order or by local memory.
        self.cleanup_word_identity();
        self.recalculate_daily_stats();
    }

    pub fn get_card(&self, card_id: Ulid) -> Option<&StudyCard> {
        self.study_cards.get(&card_id)
    }

    pub fn study_cards(&self) -> &HashMap<Ulid, StudyCard> {
        &self.study_cards
    }

    pub fn lesson_history(&self) -> &[DailyHistoryItem] {
        self.stats.history()
    }

    /// Сырой лог ревью (бакеты по часам/просрочке). Пишется доменом при
    /// каждом ревью слова независимо от UI; UI его сейчас не читает —
    /// данные хранятся ради будущей аналитики.
    pub fn insights(&self) -> &InsightsLog {
        &self.insights
    }

    pub fn new_cards_studied_today(&self) -> usize {
        self.stats.new_cards_studied_today()
    }

    pub fn phrase_cards_studied_today(&self) -> usize {
        self.stats.phrase_cards_studied_today()
    }

    pub fn get_known_kanji(&self) -> HashSet<char> {
        self.study_cards
            .values()
            .filter_map(|study_card| match study_card.card() {
                Card::Kanji(kanji_card) if study_card.memory().is_known_card() => {
                    kanji_card.kanji().text().chars().next()
                },
                _ => None,
            })
            .collect()
    }

    /// Известные счётные суффиксы (issue #415) — зеркало `get_known_kanji`
    /// для пометок в дровере заведения.
    pub fn get_known_counters(&self) -> HashSet<String> {
        self.study_cards
            .values()
            .filter_map(|study_card| match study_card.card() {
                Card::Counter(counter_card) if study_card.memory().is_known_card() => {
                    Some(counter_card.suffix().to_string())
                },
                _ => None,
            })
            .collect()
    }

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
        // so future companion auto-creation should not be suppressed by a stale
        // dismissal. The companion path skips blocklisted words BEFORE reaching
        // `create_card`, so this eviction never fires for companion cards.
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
    /// divergence is a batch spanning local midnight, where the per-card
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

    fn build_cards_by_type(&self) -> HashMap<CardType, Vec<Card>> {
        let mut map: HashMap<CardType, Vec<Card>> = HashMap::new();
        for study_card in self.study_cards.values() {
            let card_type = CardType::from(study_card.card());
            map.entry(card_type)
                .or_default()
                .push(study_card.card().clone());
        }
        map
    }

    /// A variant cannot be created beside an existing card with the same
    /// checked key. The canonical spelling is exempt: a historical variant
    /// must not block adding the dictionary word (uwuwu#1759).
    fn variant_key_conflict(&self, card: &Card) -> bool {
        let Card::Vocabulary(vocab) = card else {
            return false;
        };
        let key = word_key(vocab.word().text());
        if key.is_canonical_surface(vocab.word().text()) {
            return false;
        }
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
        }) || self.variant_key_conflict(card)
        {
            return Err(OrigaError::DuplicateCard {
                question: card.content_key(),
            });
        }

        Ok(())
    }

    pub fn cards_to_lesson(
        &self,
        budget: DailyBudget,
        jlpt_content: &JlptContent,
        user_level: JapaneseLevel,
        native_language: NativeLanguage,
    ) -> LessonData {
        self.cards_to_lesson_with_policy(
            budget,
            jlpt_content,
            user_level,
            native_language,
            NewCardPolicy::Inject,
        )
    }

    /// Вариант с явной политикой новых карт (docs/acquaintance-mode.md §9.3
    /// S3): `Exclude` держит незнакомые карты вне урока независимо от пути
    /// попадания (впрыск/избранное/padding/companions); фразы освобождены.
    pub fn cards_to_lesson_with_policy(
        &self,
        budget: DailyBudget,
        jlpt_content: &JlptContent,
        user_level: JapaneseLevel,
        native_language: NativeLanguage,
        new_card_policy: NewCardPolicy,
    ) -> LessonData {
        let core = lesson_builder::build_lesson_core(
            self,
            budget.new_cards_per_day(),
            jlpt_content,
            native_language,
            new_card_policy,
        );
        let with_companions = kanji_companions::add_kanji_companions(
            core,
            self,
            user_level,
            native_language,
            chrono::Utc::now(),
        );
        let with_companions = match new_card_policy {
            NewCardPolicy::Inject => with_companions,
            NewCardPolicy::Exclude => {
                lesson_builder::drop_new_cards(with_companions, self, new_card_policy)
            },
        };
        let interleaved = lesson_builder::interleave_core_by_type(with_companions);
        // NEW anchored phrases are capped per LESSON (not per day): every
        // lesson of the day receives the full allowance, so an evening
        // lesson is no longer starved by a morning one (see DailyBudget).
        let mut phrase_new_budget = budget.new_phrases_per_lesson();
        let with_phrases =
            lesson_builder::add_phrases(interleaved, self, native_language, &mut phrase_new_budget);
        let spaced = lesson_builder::redistribute_core_for_spacing(with_phrases);
        // FINAL layout pass (#528): example companions attach to their
        // words with a random gap. Must run after every reshuffling pass
        // (interleave / redistribute) — those would carry the companion
        // away from the word it belongs to.
        let with_premieres =
            example_companions::attach_example_companions(spaced, self, &mut rand::rng());
        // #528 v3: due example SRS cards mix in last («like phrases»):
        // own schedule, deduped against every slot the lesson has.
        example_companions::mix_due_example_cards(
            with_premieres,
            self,
            chrono::Utc::now(),
            &mut rand::rng(),
        )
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

    pub fn create_companion_vocab_cards(
        &mut self,
        kanji_char: &str,
        native_language: &NativeLanguage,
    ) -> Vec<StudyCard> {
        let kanji_info = match get_kanji_info(kanji_char) {
            Ok(info) => info,
            Err(_) => {
                tracing::debug!(kanji = %kanji_char, "Kanji not found, skipping companion creation");
                return Vec::new();
            },
        };

        let mut created = Vec::new();
        for word in kanji_info.popular_words().iter().take(MAX_COMPANION_WORDS) {
            // Guard: removed-слова аудита словаря компаньонами
            // не создаются ни в одном пайплайне.
            if is_removed_companion_word(word) {
                tracing::debug!(
                    kanji = %kanji_char,
                    word = %word,
                    "Companion word is in the audit removal list, skipping"
                );
                continue;
            }
            let companion_key = word_key(word);
            if self.deleted_companion_words.contains(word.as_str())
                || self
                    .deleted_companion_words
                    .contains(companion_key.as_str())
            {
                tracing::debug!(
                    kanji = %kanji_char,
                    word = %word,
                    "Companion word previously dismissed by user, skipping"
                );
                continue;
            }
            match VocabularyCard::from_known_word(word, native_language) {
                Ok(vocab_card) => match self.create_card(Card::Vocabulary(vocab_card)) {
                    Ok(study_card) => {
                        tracing::debug!(kanji = %kanji_char, word = %word, "Companion vocab card created");
                        created.push(study_card);
                    },
                    Err(OrigaError::DuplicateCard { .. }) => {
                        tracing::debug!(kanji = %kanji_char, word = %word, "Companion already exists, skipping");
                    },
                    Err(e) => {
                        tracing::warn!(kanji = %kanji_char, word = %word, error = %e, "Failed to create companion card");
                    },
                },
                Err(_) => {
                    tracing::debug!(kanji = %kanji_char, word = %word, "No translation for companion word, skipping");
                },
            }
        }
        created
    }

    /// Idempotent cleanup of historical duplicates by the checked key.
    ///
    /// The winner is the card already stored under the canonical spelling,
    /// otherwise the smallest Ulid. Memory from all losers is merged into
    /// the winner; losers are removed with an id tombstone but without
    /// touching the dismissed-companion blocklist. No card content is
    /// rewritten. Example cards follow their word's key.
    pub fn cleanup_word_identity(&mut self) -> WordIdentityCleanupReport {
        let mut groups: HashMap<String, Vec<Ulid>> = HashMap::new();
        for (id, study) in self.study_cards() {
            if let Card::Vocabulary(vocab) = study.card() {
                groups
                    .entry(word_key(vocab.word().text()).as_str().to_string())
                    .or_default()
                    .push(*id);
            }
        }

        let mut report = WordIdentityCleanupReport::default();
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
                    self.study_cards.get(id).is_some_and(|sc| {
                        matches!(sc.card(), Card::Vocabulary(vocab) if vocab.word().text() == key)
                    })
                })
                .unwrap_or(ids[0]);
            for loser in ids.iter().copied().filter(|id| *id != winner) {
                let Some(loser_card) = self.study_cards.remove(&loser) else {
                    continue;
                };
                if let Some(winner_card) = self.study_cards.get_mut(&winner) {
                    winner_card.merge(&loser_card);
                }
                self.deleted_cards.insert(loser);
                report.removed.push(loser);
            }
            report.kept.push((winner, key));
            report.groups_merged += 1;
        }

        let mut example_groups: HashMap<(String, u32), Vec<Ulid>> = HashMap::new();
        for (id, study) in self.study_cards() {
            if let Card::Example(example) = study.card() {
                example_groups
                    .entry((
                        word_key(example.word()).as_str().to_string(),
                        example.sentence_id(),
                    ))
                    .or_default()
                    .push(*id);
            }
        }
        for ((key, sentence_id), mut ids) in example_groups {
            ids.sort_unstable();
            let winner = ids[0];
            for loser in ids.iter().copied().filter(|id| *id != winner) {
                let Some(loser_card) = self.study_cards.remove(&loser) else {
                    continue;
                };
                if let Some(winner_card) = self.study_cards.get_mut(&winner) {
                    winner_card.merge(&loser_card);
                }
                self.deleted_cards.insert(loser);
                report.removed.push(loser);
            }
            if let Some(winner_card) = self.study_cards.get_mut(&winner) {
                let Card::Example(example) = winner_card.card() else {
                    continue;
                };
                if example.word() != key {
                    winner_card.replace_card(Card::Example(ExampleCard::new(key, sentence_id)));
                }
            }
        }

        report.unresolved = word_identity_key::WORD_CANDIDATES
            .iter()
            .filter(|surface| {
                self.study_cards().values().any(|sc| {
                    matches!(sc.card(), Card::Vocabulary(vocab) if vocab.word().text() == **surface)
                })
            })
            .map(|surface| surface.to_string())
            .collect();
        self.recalculate_daily_stats();
        report
    }

    fn recalculate_daily_stats(&mut self) {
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
                Stability::new(stability).unwrap(),
                Difficulty::new(3.0).unwrap(),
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

    /// Закрытие руки знакомства (docs/acquaintance-mode.md): каждой ещё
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
