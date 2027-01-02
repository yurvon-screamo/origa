//! Read access to the set: construction, merge and the known-set projections.

use std::collections::{HashMap, HashSet};

use ulid::Ulid;

use super::word_identity_merge;
use super::{Card, DailyHistoryItem, InsightsLog, KnowledgeSet, StatsTracker, StudyCard};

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
        // index so `create_card` falls back to the linear uniqueness scan.
        self.import_dedup_index = None;
        self.deleted_companion_words
            .extend(new_values.deleted_companion_words.iter().cloned());
        let mut tombstones = self.deleted_cards.clone();
        tombstones.extend(new_values.deleted_cards.iter().copied());
        word_identity_merge::merge_incoming(self, &new_values.study_cards, &tombstones);
        word_identity_merge::merge_deleted(self, &new_values.deleted_cards);
        self.stats.merge(&new_values.stats);
        self.insights.merge(&new_values.insights);
        self.cleanup_for_merge();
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
}
