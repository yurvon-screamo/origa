use chrono::{DateTime, Duration, Utc};

use super::{CardType, DailyHistoryItem, KnowledgeSet};

#[derive(Clone, Default)]
pub struct TodayOverview {
    pub new_count: usize,
    pub learned_count: usize,
    pub in_progress_count: usize,
    pub difficult_count: usize,
    pub new_delta: Option<i32>,
    pub learned_delta: Option<i32>,
    pub in_progress_delta: Option<i32>,
    pub difficult_delta: Option<i32>,
}

impl TodayOverview {
    pub fn total(&self) -> usize {
        self.new_count + self.learned_count + self.in_progress_count + self.difficult_count
    }
}

#[derive(Clone, Default)]
pub struct RatingRatio {
    pub percentage: u8,
    pub positive_count: usize,
    pub negative_count: usize,
}

pub fn compute_today_overview(
    knowledge_set: &KnowledgeSet,
    history: &[DailyHistoryItem],
    today_start: DateTime<Utc>,
) -> TodayOverview {
    let mut overview = TodayOverview::default();

    for study_card in knowledge_set.study_cards().values() {
        let card = study_card.card();
        if matches!(CardType::from(card), CardType::Phrase) {
            continue;
        }
        let memory = study_card.memory();
        if memory.is_new() {
            overview.new_count += 1;
        } else if memory.is_high_difficulty() {
            overview.difficult_count += 1;
        } else if memory.is_known_card() {
            overview.learned_count += 1;
        } else {
            overview.in_progress_count += 1;
        }
    }

    // Дельта — «сегодня против календарного вчера» (uwuwu#3135, R1):
    // по последней записи каждого дня; без записи вчера дельты нет.
    let latest_in = |from: DateTime<Utc>, to: Option<DateTime<Utc>>| {
        history
            .iter()
            .filter(|item| item.timestamp() >= from && to.is_none_or(|to| item.timestamp() < to))
            .max_by_key(|item| item.timestamp())
    };
    let yesterday = latest_in(today_start - Duration::days(1), Some(today_start));
    let today = latest_in(today_start, None);
    if let Some((today, yesterday)) = today.zip(yesterday) {
        overview.new_delta = Some((today.new_words() as i64 - yesterday.new_words() as i64) as i32);
        overview.learned_delta =
            Some((today.known_words() as i64 - yesterday.known_words() as i64) as i32);
        overview.in_progress_delta =
            Some((today.in_progress_words() as i64 - yesterday.in_progress_words() as i64) as i32);
        overview.difficult_delta = Some(
            (today.high_difficulty_words() as i64 - yesterday.high_difficulty_words() as i64)
                as i32,
        );
    }

    overview
}

pub fn compute_rating_ratio(history: &[DailyHistoryItem]) -> Option<RatingRatio> {
    let mut positive = 0usize;
    let mut negative = 0usize;

    for item in history {
        positive += item.positive_ratings();
        negative += item.negative_ratings();
    }

    let total = positive + negative;
    if total == 0 {
        return None;
    }

    let percentage = (positive as f64 / total as f64 * 100.0).round() as u8;

    Some(RatingRatio {
        percentage,
        positive_count: positive,
        negative_count: negative,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::knowledge::DailyStatsUpdate;
    use crate::domain::{
        Card, DailyHistoryItem, KnowledgeSet, RateMode, Rating, RatingContext, VocabularyCard,
        value_objects::Question,
    };

    fn create_vocab_card(word: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).unwrap(),
        ))
    }

    #[test]
    fn compute_today_overview_empty_data() {
        let ks = KnowledgeSet::new();
        let history: Vec<DailyHistoryItem> = vec![];

        let overview = compute_today_overview(&ks, &history, Utc::now());

        assert_eq!(overview.new_count, 0);
        assert_eq!(overview.learned_count, 0);
        assert_eq!(overview.in_progress_count, 0);
        assert_eq!(overview.difficult_count, 0);
        assert_eq!(overview.total(), 0);
        assert!(overview.new_delta.is_none());
        assert!(overview.learned_delta.is_none());
        assert!(overview.in_progress_delta.is_none());
        assert!(overview.difficult_delta.is_none());
    }

    #[test]
    fn compute_today_overview_with_cards_of_different_statuses() {
        let mut ks = KnowledgeSet::new();

        let _card1 = ks.create_card(create_vocab_card("猫")).unwrap();
        let _card2 = ks.create_card(create_vocab_card("犬")).unwrap();
        let card3 = ks.create_card(create_vocab_card("鳥")).unwrap();

        ks.mark_card_as_known(*card3.card_id()).unwrap();

        let overview = compute_today_overview(&ks, ks.lesson_history(), Utc::now());

        assert_eq!(overview.new_count, 2);
        assert_eq!(overview.learned_count, 1);
        assert_eq!(overview.in_progress_count, 0);
        assert_eq!(overview.difficult_count, 0);
        assert_eq!(overview.total(), 3);
    }

    fn item(timestamp: DateTime<Utc>, new: usize, known: usize) -> DailyHistoryItem {
        let mut item = DailyHistoryItem::new();
        item.update_stats(DailyStatsUpdate {
            avg_stability: 0.0,
            avg_difficulty: 0.0,
            total_words: new + known,
            known_words: known,
            new_words: new,
            in_progress_words: 0,
            high_difficulty_words: 0,
            positive_ratings: 0,
            negative_ratings: 0,
            total_ratings: 0,
            new_cards_studied_today: 0,
            phrase_cards_studied_today: 0,
        });
        item.set_timestamp_for_test(timestamp);
        item
    }

    fn deltas(overview: &TodayOverview) -> [Option<i32>; 4] {
        [
            overview.new_delta,
            overview.learned_delta,
            overview.in_progress_delta,
            overview.difficult_delta,
        ]
    }

    /// Между вчера и сегодня нет записи (пропущенный день): дельта
    /// «сегодня против вчера» не считается, а не против последней
    /// записи (uwuwu#3135, R1).
    #[test]
    fn overview_delta_is_none_without_yesterday_record() {
        let ks = KnowledgeSet::new();
        let today_start = Utc::now();
        let history = [
            item(today_start - Duration::days(2), 10, 5),
            item(today_start + Duration::hours(1), 7, 14),
        ];

        assert_eq!(
            deltas(&compute_today_overview(&ks, &history, today_start)),
            [None; 4]
        );
    }

    #[test]
    fn overview_delta_compares_today_with_yesterday() {
        let ks = KnowledgeSet::new();
        let today_start = Utc::now();
        let history = [
            item(today_start - Duration::days(2), 1, 1),
            item(today_start - Duration::hours(3), 10, 5),
            item(today_start + Duration::hours(1), 7, 14),
        ];

        assert_eq!(
            deltas(&compute_today_overview(&ks, &history, today_start)),
            [Some(-3), Some(9), Some(0), Some(0)]
        );
    }

    /// Из нескольких записей каждого дня берётся последняя (вчера —
    /// запись 20 часов назад, а не 22; сегодня — запись 2 часа спустя).
    #[test]
    fn overview_delta_takes_the_latest_record_of_each_day() {
        let ks = KnowledgeSet::new();
        let today_start = Utc::now();
        let history = [
            item(today_start - Duration::hours(20), 12, 3),
            item(today_start + Duration::hours(1), 8, 9),
            item(today_start - Duration::hours(22), 10, 5),
            item(today_start + Duration::hours(2), 7, 14),
        ];

        assert_eq!(
            deltas(&compute_today_overview(&ks, &history, today_start)),
            [Some(-5), Some(11), Some(0), Some(0)]
        );
    }

    #[test]
    fn compute_rating_ratio_with_history() {
        let mut ks = KnowledgeSet::new();

        let card1 = ks.create_card(create_vocab_card("猫")).unwrap();
        let card2 = ks.create_card(create_vocab_card("犬")).unwrap();

        ks.rate_card(
            *card1.card_id(),
            Rating::Good,
            RateMode::ShortTerm,
            RatingContext::Explicit,
        )
        .unwrap();
        ks.rate_card(
            *card2.card_id(),
            Rating::Again,
            RateMode::ShortTerm,
            RatingContext::Explicit,
        )
        .unwrap();

        let result = compute_rating_ratio(ks.lesson_history());

        assert!(result.is_some());
        let ratio = result.unwrap();
        assert_eq!(ratio.positive_count, 1);
        assert_eq!(ratio.negative_count, 1);
        assert_eq!(ratio.percentage, 50);
    }

    #[test]
    fn compute_rating_ratio_empty_history() {
        let result = compute_rating_ratio(&[]);

        assert!(result.is_none());
    }
}
