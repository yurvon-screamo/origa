use super::*;
use crate::domain::knowledge::daily_history::DailyStatsUpdate;
use crate::domain::knowledge::stats_updater;
use crate::domain::{Card, Question, VocabularyCard};
use chrono::{Duration, FixedOffset, TimeZone, Utc};

use crate::domain::local_day::DayClock;

fn create_test_history_item(
    timestamp: chrono::DateTime<Utc>,
    new_studied: u32,
    phrase_studied: u32,
) -> DailyHistoryItem {
    let mut item = DailyHistoryItem::new();
    item.update_stats(DailyStatsUpdate {
        avg_stability: 0.5,
        avg_difficulty: 0.3,
        total_words: 10,
        known_words: 5,
        new_words: 5,
        in_progress_words: 0,
        high_difficulty_words: 0,
        positive_ratings: 1,
        negative_ratings: 0,
        total_ratings: 1,
        new_cards_studied_today: new_studied,
        phrase_cards_studied_today: phrase_studied,
    });
    item.set_timestamp_for_test(timestamp);
    item
}

#[test]
fn new_tracker_has_empty_history() {
    let tracker = StatsTracker::new();
    assert!(tracker.history().is_empty());
    assert_eq!(tracker.new_cards_studied_today(), 0);
    assert_eq!(tracker.phrase_cards_studied_today(), 0);
}

#[test]
fn merge_combines_history_from_different_days() {
    let now = Utc::now();
    let yesterday = now - Duration::days(1);

    let mut tracker1 = StatsTracker::new();
    tracker1
        .lesson_history
        .push(create_test_history_item(now, 3, 0));

    let mut tracker2 = StatsTracker::new();
    tracker2
        .lesson_history
        .push(create_test_history_item(yesterday, 5, 2));

    tracker1.merge(&tracker2);

    assert_eq!(tracker1.history().len(), 2);
    assert_eq!(tracker1.history()[0].new_cards_studied_today(), 5);
    assert_eq!(tracker1.history()[1].new_cards_studied_today(), 3);
}

#[test]
fn merge_takes_max_for_same_day() {
    let now = Utc::now();

    let mut tracker1 = StatsTracker::new();
    tracker1
        .lesson_history
        .push(create_test_history_item(now, 3, 1));

    let mut tracker2 = StatsTracker::new();
    tracker2
        .lesson_history
        .push(create_test_history_item(now, 7, 4));

    tracker1.merge(&tracker2);

    assert_eq!(tracker1.history().len(), 1);
    assert_eq!(tracker1.history()[0].new_cards_studied_today(), 7);
    assert_eq!(tracker1.history()[0].phrase_cards_studied_today(), 4);
}

#[test]
fn merge_sorts_history_by_timestamp() {
    let now = Utc::now();
    let day1 = now - Duration::days(2);
    let day2 = now - Duration::days(1);

    let mut tracker1 = StatsTracker::new();
    tracker1
        .lesson_history
        .push(create_test_history_item(now, 1, 0));

    let mut tracker2 = StatsTracker::new();
    tracker2
        .lesson_history
        .push(create_test_history_item(day1, 5, 0));
    tracker2
        .lesson_history
        .push(create_test_history_item(day2, 3, 0));

    tracker1.merge(&tracker2);

    assert_eq!(tracker1.history().len(), 3);
    assert!(tracker1.history()[0].timestamp() < tracker1.history()[1].timestamp());
    assert!(tracker1.history()[1].timestamp() < tracker1.history()[2].timestamp());
}

#[test]
fn serialization_roundtrip_preserves_data() {
    let now = Utc::now();
    let mut tracker = StatsTracker::new();
    tracker
        .lesson_history
        .push(create_test_history_item(now, 4, 2));

    let json = serde_json::to_string(&tracker).unwrap();
    let deserialized: StatsTracker = serde_json::from_str(&json).unwrap();

    assert_eq!(tracker, deserialized);
}

#[test]
fn knowledge_set_serialization_uses_lesson_history_key() {
    use crate::domain::knowledge::KnowledgeSet;

    let ks = KnowledgeSet::new();
    let json = serde_json::to_string(&ks).unwrap();

    assert!(
        json.contains("\"lesson_history\":[]"),
        "JSON must use 'lesson_history' key for backward compatibility, got: {json}"
    );
    assert!(
        !json.contains("\"stats\""),
        "JSON must not contain 'stats' key, got: {json}"
    );
}

#[test]
fn knowledge_set_deserializes_old_format() {
    use crate::domain::knowledge::KnowledgeSet;

    let old_json = r#"{"study_cards":{},"deleted_cards":[],"lesson_history":[]}"#;
    let ks: KnowledgeSet = serde_json::from_str(old_json).unwrap();

    assert!(ks.lesson_history().is_empty());
    assert!(ks.study_cards().is_empty());
}

fn single_vocab_study_cards() -> HashMap<Ulid, StudyCard> {
    let mut cards = HashMap::new();
    cards.insert(
        Ulid::new(),
        StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new("猫".to_string()).unwrap(),
        ))),
    );
    cards
}

/// Контексты тестов: Москва (+3). «Сейчас» — 01:00 3 января (22:00Z 2 января),
/// учебный день 2 января; инстанты «сейчас»/«вчера» — 22:00 и 19:00 по Москве.
fn moscow_clock(local_date: &str, hour: u32, minute: u32) -> DayClock {
    let parts: (i32, u32, u32) = (
        local_date[0..4].parse().unwrap(),
        local_date[5..7].parse().unwrap(),
        local_date[8..10].parse().unwrap(),
    );
    let offset = FixedOffset::east_opt(3 * 3600).unwrap();
    DayClock::local(
        offset,
        offset
            .with_ymd_and_hms(parts.0, parts.1, parts.2, hour, minute, 0)
            .unwrap(),
    )
}

fn night_clock() -> DayClock {
    moscow_clock("2027-01-03", 1, 0)
}

#[test]
fn new_cards_studied_today_takes_last_bucket_when_duplicates_exist() {
    // Arrange: the last item is always inside the current local day; the
    // first (`now − 1s`) may or may not be (if the test runs within the
    // first second of a local day it already belongs to yesterday) — the
    // assertion targets the last match either way
    let now = Utc::now();
    let mut tracker = StatsTracker::new();
    tracker
        .lesson_history
        .push(create_test_history_item(now - Duration::seconds(1), 5, 0));
    tracker
        .lesson_history
        .push(create_test_history_item(now, 2, 0));

    // Act & Assert
    assert_eq!(
        tracker.new_cards_studied_today(),
        2,
        "read must take the last bucket of the day, same one writes target"
    );
}

// --- Учебный день с 04:00 (uwuwu#3568) ---

#[test]
fn update_history_stamp_on_day_boundary_lands_in_new_bucket() {
    // Arrange: 03:59 3 января — последний инстант дня 2 января
    let boundary = moscow_clock("2027-01-03", 4, 0);
    let study_cards = single_vocab_study_cards();
    let mut lesson_history = vec![create_test_history_item(
        boundary.now() - Duration::seconds(60),
        5,
        0,
    )];

    // Act
    stats_updater::update_history(
        &study_cards,
        &mut lesson_history,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &boundary,
    );

    // Assert
    assert_eq!(
        lesson_history.len(),
        2,
        "a rating at the boundary opens a new bucket"
    );
    assert_eq!(lesson_history[0].new_cards_studied_today(), 5);
    assert_eq!(lesson_history[1].new_cards_studied_today(), 1);
}

#[test]
fn update_history_increments_last_matching_bucket_when_duplicates_exist() {
    // Arrange: legacy UTC-split duplicate — two items of the same study day
    let clock = night_clock();
    let study_cards = single_vocab_study_cards();
    let mut lesson_history = vec![
        create_test_history_item(clock.now() - Duration::hours(3), 5, 0),
        create_test_history_item(clock.now(), 2, 0),
    ];

    // Act
    stats_updater::update_history(
        &study_cards,
        &mut lesson_history,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &clock,
    );

    // Assert
    assert_eq!(
        lesson_history.len(),
        2,
        "the matching bucket is reused, not duplicated"
    );
    assert_eq!(lesson_history[0].new_cards_studied_today(), 5);
    assert_eq!(
        lesson_history[1].new_cards_studied_today(),
        3,
        "the last match takes the increment"
    );
}

/// Вечер 2 января и 01:00 3 января по Москве — один учебный день: одна
/// запись истории, лимит списан за обе сессии.
#[test]
fn evening_and_one_am_land_in_one_study_day_bucket() {
    let evening = moscow_clock("2027-01-02", 22, 0);
    let night = night_clock();
    let study_cards = single_vocab_study_cards();
    let mut tracker = StatsTracker::new();

    tracker.update_at(
        &study_cards,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &evening,
    );
    tracker.update_at(
        &study_cards,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &night,
    );

    assert_eq!(
        tracker.history().len(),
        1,
        "one item for the whole study day"
    );
    assert_eq!(tracker.new_cards_studied_today_at(&night), 2);
}

/// 03:59 → 04:00: в 03:59 лимит не восстановился, в 04:00 списанное
/// уходит в «вчера», новая оценка открывает новую запись.
#[test]
fn limit_resets_at_four_am_all_at_once() {
    let study_cards = single_vocab_study_cards();
    let mut tracker = StatsTracker::new();
    let night = night_clock();
    tracker.update_at(
        &study_cards,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &night,
    );
    assert_eq!(tracker.new_cards_studied_today_at(&night), 1);

    let before = moscow_clock("2027-01-03", 3, 59);
    assert_eq!(
        tracker.new_cards_studied_today_at(&before),
        1,
        "03:59 is still the previous day"
    );

    let after = moscow_clock("2027-01-03", 4, 0);
    assert_eq!(
        tracker.new_cards_studied_today_at(&after),
        0,
        "04:00 resets the limit"
    );
    tracker.update_at(
        &study_cards,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &after,
    );
    assert_eq!(tracker.history().len(), 2);
    assert_eq!(tracker.new_cards_studied_today_at(&after), 1);
    assert_eq!(
        tracker.new_cards_studied_today_at(&moscow_clock("2027-01-04", 1, 0)),
        1,
        "01:00 of the next calendar date still counts to the study day of 3 January"
    );
}

/// `register_acquaintance_completions` и `recalculate` идут через тот же
/// бакет: пересчёт после 04:00 не подхватывает запись ночи.
#[test]
fn recalculate_preserves_counters_only_of_the_same_study_day() {
    let study_cards = single_vocab_study_cards();
    let mut tracker = StatsTracker::new();
    let night = night_clock();
    tracker.register_acquaintance_completions_at(&study_cards, 4, &night);
    tracker.recalculate_at(&study_cards, &night);
    assert_eq!(tracker.new_cards_studied_today_at(&night), 4);
    assert_eq!(tracker.history().len(), 1);

    let after = moscow_clock("2027-01-03", 4, 0);
    tracker.recalculate_at(&study_cards, &after);
    assert_eq!(tracker.new_cards_studied_today_at(&after), 0);
    assert_eq!(tracker.history().len(), 2, "04:00 opens a new item");
    assert_eq!(tracker.history()[0].new_cards_studied_today(), 4);
}

/// Слияние устройств: локальная запись в 23:00 и удалённая в 02:00
/// следующей календарной даты (одна зона) — один учебный день, счётчики
/// по `max`.
#[test]
fn merge_joins_items_of_one_study_day_across_midnight() {
    let clock = moscow_clock("2027-01-03", 3, 0);
    let mut local = StatsTracker::new();
    local.lesson_history.push(create_test_history_item(
        moscow_clock("2027-01-02", 23, 0).now(),
        3,
        1,
    ));
    let mut remote = StatsTracker::new();
    remote.lesson_history.push(create_test_history_item(
        moscow_clock("2027-01-03", 2, 0).now(),
        5,
        0,
    ));

    local.merge_at(&remote, &clock);

    assert_eq!(local.history().len(), 1);
    assert_eq!(local.history()[0].new_cards_studied_today(), 5);
    assert_eq!(local.history()[0].phrase_cards_studied_today(), 1);
    assert_eq!(local.new_cards_studied_today_at(&clock), 5);
}

/// Слияние разных дней остаётся разными записями.
#[test]
fn merge_keeps_items_of_different_study_days_apart() {
    let clock = night_clock();
    let mut local = StatsTracker::new();
    local.lesson_history.push(create_test_history_item(
        moscow_clock("2027-01-01", 12, 0).now(),
        3,
        0,
    ));
    let mut remote = StatsTracker::new();
    remote
        .lesson_history
        .push(create_test_history_item(clock.now(), 5, 0));

    local.merge_at(&remote, &clock);

    assert_eq!(local.history().len(), 2);
}

/// Смена таймзоны: одна история, клоки +3 и +9. Каждый айтем ровно в
/// одном дне при каждом клоке, сумма счётчиков по истории не меняется;
/// писатель не расщепляет ключ дня на два айтема.
#[test]
fn timezone_change_keeps_every_item_in_exactly_one_day() {
    let start = Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap();
    let mut tracker = StatsTracker::new();
    for i in 0..12 {
        tracker.lesson_history.push(create_test_history_item(
            start + Duration::hours(7 * i),
            1,
            0,
        ));
    }
    let total: u32 = tracker
        .history()
        .iter()
        .map(|i| i.new_cards_studied_today())
        .sum();
    let now = start + Duration::hours(7 * 11);

    for hours in [3, 9] {
        let clock = DayClock::new(FixedOffset::east_opt(hours * 3600).unwrap(), now);
        let per_day: std::collections::BTreeMap<_, u32> =
            tracker
                .history()
                .iter()
                .fold(std::collections::BTreeMap::new(), |mut acc, item| {
                    *acc.entry(clock.day_of(item.timestamp())).or_default() +=
                        item.new_cards_studied_today();
                    acc
                });
        assert_eq!(
            per_day.values().sum::<u32>(),
            total,
            "offset +{hours}: nothing lost"
        );
        let distinct_days = tracker
            .history()
            .iter()
            .map(|i| clock.day_of(i.timestamp()))
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        assert_eq!(
            per_day.len(),
            distinct_days,
            "offset +{hours}: every item lands in exactly one day"
        );
    }

    // Писатель: две записи в один день остаются одним айтемом.
    let study_cards = single_vocab_study_cards();
    let clock = DayClock::new(FixedOffset::east_opt(3 * 3600).unwrap(), now);
    let before = tracker.history().len();
    tracker.update_at(
        &study_cards,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &clock,
    );
    tracker.update_at(
        &study_cards,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &clock,
    );
    assert_eq!(
        tracker.history().len(),
        before,
        "same day key: both writes land in the existing item"
    );
    assert_eq!(tracker.new_cards_studied_today_at(&clock), 3);
}

/// Документированное поведение перелёта: запись дня 2 января по Москве
/// (15:00) остаётся «сегодня» и в 22:00 по Токио (тот же день), но в
/// 04:00 по Самоа (−11) «сегодня» уже другой день — лимит сбрасывается раньше.
#[test]
fn travel_moves_the_boundary_pinned() {
    let study_cards = single_vocab_study_cards();
    let mut tracker = StatsTracker::new();
    let moscow = moscow_clock("2027-01-02", 15, 0);
    tracker.update_at(
        &study_cards,
        Rating::Good,
        true,
        false,
        RateMode::StandardLesson,
        &moscow,
    );
    let ts = moscow.now();

    let tokyo = DayClock::new(
        FixedOffset::east_opt(9 * 3600).unwrap(),
        ts + Duration::hours(1),
    );
    assert_eq!(
        tracker.new_cards_studied_today_at(&tokyo),
        1,
        "east: same study day"
    );

    let samoa = DayClock::new(
        FixedOffset::east_opt(-11 * 3600).unwrap(),
        ts + Duration::hours(13),
    );
    assert_eq!(
        tracker.new_cards_studied_today_at(&samoa),
        0,
        "west: the day has already changed"
    );
}
