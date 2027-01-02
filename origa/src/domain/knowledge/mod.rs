mod card;
mod card_status;
mod counter;
mod daily_history;
mod empty_diagnosis;
mod example_card;
mod example_companions;
mod grammar;
mod import_dedup;
mod insights_log;
mod kanji;
pub mod kanji_structure;
mod knowledge_access;
mod knowledge_mutation;
mod knowledge_rating;
mod knowledge_selection;
pub mod knowledge_set_codec;
pub mod lesson;
mod lesson_builder;
mod new_cards_horizon;
mod phrase;
mod progress_queries;
mod stats_tracker;
mod stats_updater;
#[cfg(test)]
mod tests;
pub mod vocabulary;
mod word_identity;
mod word_identity_aliases;
mod word_identity_key;
mod word_identity_merge;

use card::ImportDedupKey;
pub use card::{Card, CardType, StudyCard};
pub use card_status::CardStatus;
pub use counter::{CounterBindingMemory, CounterCard};
#[cfg(test)]
pub(crate) use daily_history::DailyStatsUpdate;
pub use daily_history::{DailyHistoryItem, estimate_completion_date};
pub use empty_diagnosis::{LessonEmptyDiagnosis, diagnose_empty_lesson};
pub use example_card::ExampleCard;
pub use grammar::GrammarRuleCard;
use import_dedup::ImportDedupIndex;
pub use insights_log::InsightsLog;
pub use kanji::{ExampleKanjiWord, KanjiCard};
pub use lesson::{
    ConstructorZone, ContrastOption, CounterBindingItem, ExampleCandidate, GrammarInfo,
    GrammarQuizCard, KanjiMeaningCard, KanjiWordReadingCard, KanjiWritingCard, LessonCard,
    LessonCardView, LessonData, LessonRandomizer, LessonViewGenerator, QuizCard, QuizMode,
    QuizOption, YesNoCard, count_unknown_words, deck_vocabulary_words, pick_easiest_example,
    refresh_phrase_views,
};
pub use lesson_builder::{MAX_LESSON_SIZE, NewCardPolicy};
pub(crate) use lesson_builder::{distribute_new_cards, jlpt_sort_key};
pub use new_cards_horizon::{
    NewCardsHorizon, due_debt_count, hand_fits_due_queue, is_due_debt, new_cards_horizon,
};
pub use phrase::PhraseCard;
pub use progress_queries::{StudyTotals, find_vocabulary_card_by_word};
pub use stats_tracker::StatsTracker;
pub(crate) use vocabulary::CreateFromTextResult;
pub use vocabulary::{VocabularyCard, install_precompute_for_cards};
pub use word_identity::{
    WordIdentityCleanupReport, WordIdentityScanGroup, WordIdentityScanReport, scan_duplicate_cards,
};
pub use word_identity_key::{
    WORD_ALIASES, WORD_CANDIDATES, WordKey, canonical_surface, keeps_in_batch, variants_of,
    word_key,
};

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ulid::Ulid;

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
    // Words of deleted Vocabulary cards. Kept since uwuwu#3447 removed
    // companion-card creation: the set still travels with sync and feeds
    // the word-identity scan. Manual `create_card` evicts the word, so a
    // dismissed word can still be re-added by hand.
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
