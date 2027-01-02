use super::local_day::{DayClock, StudyDay};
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
    clock: &DayClock,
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

    // Дельта — «сегодня против вчера» по учебному дню (uwuwu#3135, R1;
    // граница дня — uwuwu#3568): по последней записи каждого дня; без
    // записи вчера дельты нет.
    let latest_of = |day: StudyDay| {
        history
            .iter()
            .filter(|item| clock.day_of(item.timestamp()) == day)
            .max_by_key(|item| item.timestamp())
    };
    let yesterday = latest_of(clock.day().previous());
    let today = latest_of(clock.day());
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
    use chrono::{DateTime, FixedOffset, TimeZone, Utc};

    fn create_vocab_card(word: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).unwrap(),
        ))
    }

    #[test]
    fn compute_today_overview_empty_data() {
        let ks = KnowledgeSet::new();
        let history: Vec<DailyHistoryItem> = vec![];

        let overview = compute_today_overview(&ks, &history, &DayClock::ambient());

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

        let overview = compute_today_overview(&ks, ks.lesson_history(), &DayClock::ambient());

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

    /// «Сейчас» тестов дельт: Москва, 01:00 3 января.
    fn moscow_night_clock() -> DayClock {
        let offset = FixedOffset::east_opt(3 * 3600).unwrap();
        DayClock::local(
            offset,
            offset.with_ymd_and_hms(2027, 1, 3, 1, 0, 0).unwrap(),
        )
    }

    /// Инстант `hour`:00 локальной даты по Москве как UTC.
    fn moscow(local_date: &str, hour: u32) -> DateTime<Utc> {
        let parts: (i32, u32, u32) = (
            local_date[0..4].parse().unwrap(),
            local_date[5..7].parse().unwrap(),
            local_date[8..10].parse().unwrap(),
        );
        FixedOffset::east_opt(3 * 3600)
            .unwrap()
            .with_ymd_and_hms(parts.0, parts.1, parts.2, hour, 0, 0)
            .unwrap()
            .with_timezone(&Utc)
    }

    /// Между вчера и сегодня нет записи (пропущенный день): дельта
    /// «сегодня против вчера» не считается, а не против последней
    /// записи (uwuwu#3135, R1).
    #[test]
    fn overview_delta_is_none_without_yesterday_record() {
        let ks = KnowledgeSet::new();
        let history = [
            item(moscow("2026-12-31", 12), 10, 5),
            item(moscow("2027-01-02", 23), 7, 14),
        ];

        assert_eq!(
            deltas(&compute_today_overview(
                &ks,
                &history,
                &moscow_night_clock()
            )),
            [None; 4]
        );
    }

    /// Сессия в 01:00 3 января — учебный день 2 января: «вчера» это
    /// день 1 января, вечер 2 января и ночь 3 января — одна запись дня
    /// (uwuwu#3568).
    #[test]
    fn overview_delta_treats_one_am_as_the_previous_study_day() {
        let ks = KnowledgeSet::new();
        let history = [
            item(moscow("2026-12-31", 12), 1, 1),
            item(moscow("2027-01-01", 12), 10, 5),
            item(moscow("2027-01-02", 22), 12, 3),
            item(moscow("2027-01-03", 1), 7, 14),
        ];

        assert_eq!(
            deltas(&compute_today_overview(
                &ks,
                &history,
                &moscow_night_clock()
            )),
            [Some(-3), Some(9), Some(0), Some(0)]
        );
    }

    #[test]
    fn overview_delta_compares_today_with_yesterday() {
        let ks = KnowledgeSet::new();
        let history = [
            item(moscow("2026-12-31", 12), 1, 1),
            item(moscow("2027-01-01", 12), 10, 5),
            item(moscow("2027-01-02", 23), 7, 14),
        ];

        assert_eq!(
            deltas(&compute_today_overview(
                &ks,
                &history,
                &moscow_night_clock()
            )),
            [Some(-3), Some(9), Some(0), Some(0)]
        );
    }

    /// Из нескольких записей каждого дня берётся последняя (вчера —
    /// запись в 23:00 (10, 5), а не в 21:00 (12, 3); сегодня — в 01:00
    /// (8, 9), а не в 22:00 (7, 14)).
    #[test]
    fn overview_delta_takes_the_latest_record_of_each_day() {
        let ks = KnowledgeSet::new();
        let history = [
            item(moscow("2027-01-01", 21), 12, 3),
            item(moscow("2027-01-03", 1), 8, 9),
            item(moscow("2027-01-01", 23), 10, 5),
            item(moscow("2027-01-02", 22), 7, 14),
        ];

        assert_eq!(
            deltas(&compute_today_overview(
                &ks,
                &history,
                &moscow_night_clock()
            )),
            [Some(-2), Some(4), Some(0), Some(0)]
        );
    }

    /// В 04:00 день переключается везде сразу: та же история, «сейчас»
    /// 04:00 3 января — «сегодня» ещё без записи, дельты нет.
    #[test]
    fn overview_delta_switches_at_four_am() {
        let ks = KnowledgeSet::new();
        let history = [
            item(moscow("2027-01-01", 12), 10, 5),
            item(moscow("2027-01-02", 22), 7, 14),
        ];
        let offset = FixedOffset::east_opt(3 * 3600).unwrap();

        let at = |local_hour: u32, minute: u32| {
            DayClock::local(
                offset,
                offset
                    .with_ymd_and_hms(2027, 1, 3, local_hour, minute, 0)
                    .unwrap(),
            )
        };

        assert_eq!(
            deltas(&compute_today_overview(&ks, &history, &at(3, 59))),
            [Some(-3), Some(9), Some(0), Some(0)],
            "03:59 is still the study day of 2 January"
        );
        assert_eq!(
            deltas(&compute_today_overview(&ks, &history, &at(4, 0))),
            [None; 4],
            "04:00 opens 3 January, it has no record yet"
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
