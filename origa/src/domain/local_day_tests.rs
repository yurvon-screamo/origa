use super::*;
use chrono::TimeZone;
use chrono::{Duration, NaiveTime};
use rstest::rstest;

fn instant(date: &str, h: u32, min: u32) -> DateTime<Utc> {
    let (y, m, d) = (
        date[0..4].parse::<i32>().unwrap(),
        date[5..7].parse::<u32>().unwrap(),
        date[8..10].parse::<u32>().unwrap(),
    );
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
}

fn offset(hours: i32) -> FixedOffset {
    FixedOffset::east_opt(hours * 3600).unwrap()
}

fn half_offset(hours: i32, minutes: i32) -> FixedOffset {
    FixedOffset::east_opt(hours * 3600 + minutes * 60).unwrap()
}

fn day(date: &str) -> NaiveDate {
    instant(date, 0, 0).date_naive()
}

// --- StudyDay::containing и start ---

#[test]
fn whole_days_round_up_with_a_floor_of_one() {
    let now = Utc.with_ymd_and_hms(2026, 9, 20, 12, 0, 0).unwrap();
    let at = |days: i64, hour: u32| now + Duration::days(days) + Duration::hours(i64::from(hour));
    assert_eq!(whole_days_until(at(3, 0), now), 3, "exactly 72 h");
    assert_eq!(whole_days_until(at(3, 1), now), 4, "73 h rounds up");
    assert_eq!(
        whole_days_until(at(0, 1), now),
        1,
        "one hour left is one day"
    );
    assert_eq!(
        whole_days_until(now - Duration::hours(5), now),
        1,
        "a past date is never zero"
    );
}

/// Вечер и ночь после полуночи — один учебный день, день открывается в
/// 04:00, не в полночь (uwuwu#3568).
#[rstest]
// Москва +3: 22:00 02.01 (19:00Z) → день 02.01, старт 01:00Z
#[case::evening(
    offset(3),
    instant("2027-01-02", 19, 0),
    day("2027-01-02"),
    instant("2027-01-02", 1, 0)
)]
// Москва +3: 01:00 03.01 (22:00Z 02.01) → всё ещё день 02.01
#[case::past_midnight(
    offset(3),
    instant("2027-01-02", 22, 0),
    day("2027-01-02"),
    instant("2027-01-02", 1, 0)
)]
// Москва +3: 03:59 03.01 (00:59Z) → день 02.01
#[case::just_before_boundary(
    offset(3),
    instant("2027-01-03", 0, 59),
    day("2027-01-02"),
    instant("2027-01-02", 1, 0)
)]
// Москва +3: 04:00 ровно 03.01 (01:00Z) → день 03.01
#[case::at_boundary(
    offset(3),
    instant("2027-01-03", 1, 0),
    day("2027-01-03"),
    instant("2027-01-03", 1, 0)
)]
// Кирибати +14: 05:00 20.01 (15:00Z 19.01) → день 20.01, старт 14:00Z 19.01
#[case::easternmost_zone(
    offset(14),
    instant("2027-01-19", 15, 0),
    day("2027-01-20"),
    instant("2027-01-19", 14, 0)
)]
// Самоа −11: 03:59 19.01 (14:59Z) → день 18.01, старт 15:00Z 18.01
#[case::westernmost_zone(offset(-11), instant("2027-01-19", 14, 59), day("2027-01-18"), instant("2027-01-18", 15, 0))]
// Индия +05:30: 04:29 20.01 (23:00Z 19.01) → день 20.01, старт 22:30Z 19.01
#[case::india(
    half_offset(5, 30),
    instant("2027-01-19", 23, 0),
    day("2027-01-20"),
    instant("2027-01-19", 22, 30)
)]
// Аделаида +09:30: 04:29 20.01 (18:59Z 19.01) → день 20.01, старт 18:30Z 19.01
#[case::adelaide(
    half_offset(9, 30),
    instant("2027-01-19", 18, 59),
    day("2027-01-20"),
    instant("2027-01-19", 18, 30)
)]
// UTC: 04:00 ровно — день текущей даты
#[case::utc_zone(
    offset(0),
    instant("2027-01-20", 4, 0),
    day("2027-01-20"),
    instant("2027-01-20", 4, 0)
)]
fn containing_opens_the_day_at_four_am(
    #[case] offset: FixedOffset,
    #[case] ts: DateTime<Utc>,
    #[case] expected_day: NaiveDate,
    #[case] expected_start: DateTime<Utc>,
) {
    let study_day = StudyDay::containing(offset, ts);
    assert_eq!(study_day.date(), expected_day);
    assert_eq!(study_day.start(offset), expected_start);
    assert!(
        study_day.start(offset) <= ts,
        "day start must not be after the instant"
    );
}

// --- first_review_due: пины #3349 ---

#[rstest]
// +09: 23:00 локально 28-го (14:00Z) → 04:00 29-го (19:00Z 28-го)
#[case::evening_hand(offset(9), instant("2026-12-28", 14, 0), instant("2026-12-28", 19, 0))]
// +09: 09:00 локально 28-го (00:00Z) → 04:00 29-го, не 28-го
#[case::morning_hand(offset(9), instant("2026-12-28", 0, 0), instant("2026-12-28", 19, 0))]
// +09: 01:00 локально 29-го (16:00Z 28-го) → 04:00 29-го (19:00Z 28-го)
#[case::past_midnight_hand(offset(9), instant("2026-12-28", 16, 0), instant("2026-12-28", 19, 0))]
// +09: 04:00 ровно — уже сегодняшний учебный день → 04:00 29-го
#[case::at_boundary(offset(9), instant("2026-12-27", 19, 0), instant("2026-12-28", 19, 0))]
// Москва +3: 03:59 локально 29-го (00:59Z) → 04:00 29-го (01:00Z)
#[case::moscow_just_before_boundary(
    offset(3),
    instant("2026-12-29", 0, 59),
    instant("2026-12-29", 1, 0)
)]
// Самоа −11: 20:00 локально 31-го (07:00Z) → 04:00 1 января (15:00Z 31-го)
#[case::westernmost_zone(offset(-11), instant("2026-12-31", 7, 0), instant("2026-12-31", 15, 0))]
// UTC: 12:00Z 28-го → 04:00Z 29-го
#[case::utc_zone(offset(0), instant("2026-12-28", 12, 0), instant("2026-12-29", 4, 0))]
fn first_review_due_is_four_am_of_the_next_study_day(
    #[case] offset: FixedOffset,
    #[case] now: DateTime<Utc>,
    #[case] expected: DateTime<Utc>,
) {
    assert_eq!(first_review_due(offset, now), expected);
}

#[rstest]
#[case::moscow(offset(3))]
#[case::kiribati(offset(14))]
#[case::samoa(offset(-11))]
#[case::india(half_offset(5, 30))]
#[case::utc(offset(0))]
fn first_review_due_is_local_four_am_within_a_day(#[case] offset: FixedOffset) {
    let now = Utc::now();

    let due = first_review_due(offset, now);

    let local_due = due.with_timezone(&offset);
    assert!(due > now, "first review never lies in the past");
    assert!(
        due - now <= Duration::hours(24),
        "first review waits at most a day, got {}",
        due - now
    );
    assert_eq!(local_due.time(), NaiveTime::from_hms_opt(4, 0, 0).unwrap());
    // Due = 04:00 of the study day right after the current one.
    let next = StudyDay(DayClock::new(offset, now).day().date().succ_opt().unwrap());
    assert_eq!(due, next.start(offset));
}

// --- Свойства ---

/// Трое суток шагом 15 минут в каждой зоне: день меняется только на
/// инстанте, где локальное время впервые равно 04:00; каждый день длится
/// 24 часа; каждый инстант ровно в одном дне. Двойного и пропущенного дня
/// нет.
#[rstest]
#[case::moscow(offset(3))]
#[case::kiribati(offset(14))]
#[case::samoa(offset(-11))]
#[case::india(half_offset(5, 30))]
#[case::adelaide(half_offset(9, 30))]
#[case::utc(offset(0))]
fn every_instant_is_in_exactly_one_day_changing_only_at_four(#[case] offset: FixedOffset) {
    let start = instant("2027-03-27", 0, 0);
    let instants: Vec<DateTime<Utc>> = (0..=(72 * 4))
        .map(|i| start + Duration::minutes(15 * i))
        .collect();
    let days: Vec<StudyDay> = instants
        .iter()
        .copied()
        .map(|ts| StudyDay::containing(offset, ts))
        .collect();
    let runs: Vec<usize> = {
        let mut runs = vec![1];
        for pair in days.windows(2) {
            if pair[0] == pair[1] {
                *runs.last_mut().unwrap() += 1;
            } else {
                runs.push(1);
            }
        }
        runs
    };

    for ((_first, second), w) in instants
        .iter()
        .zip(instants.iter().skip(1))
        .zip(days.windows(2))
    {
        if w[0] != w[1] {
            assert_eq!(
                w[1].start(offset),
                *second,
                "the day changes exactly at the instant of local 04:00"
            );
        }
    }
    assert!(
        runs[1..runs.len() - 1].iter().all(|len| *len == 96),
        "every day lasts 24 h (96 quarter-hours), got runs {runs:?}"
    );
    assert!(
        days.windows(2).all(|w| (w[1] - w[0]).num_days() <= 1),
        "no day is skipped"
    );
}

/// Свойство с явным инвариантом «ровно один день»: для каждого инстанта
/// день содержит инстант (`start <= ts < start следующего дня`).
#[rstest]
#[case::moscow(offset(3))]
#[case::kiribati(offset(14))]
#[case::samoa(offset(-11))]
#[case::india(half_offset(5, 30))]
#[case::utc(offset(0))]
fn start_bounds_the_instant_inside_its_day(#[case] offset: FixedOffset) {
    let start = instant("2027-10-30", 0, 0);
    for i in 0..=(72 * 4) {
        let ts = start + Duration::minutes(15 * i);
        let study_day = StudyDay::containing(offset, ts);
        let day_start = study_day.start(offset);
        let next_start = study_day
            .date()
            .succ_opt()
            .unwrap()
            .and_hms_opt(4, 0, 0)
            .unwrap();
        let next_start = Utc.from_utc_datetime(
            &(next_start - chrono::Duration::seconds(i64::from(offset.local_minus_utc()))),
        );
        assert!(day_start <= ts && ts < next_start, "{ts} outside its day");
    }
}

/// Известное ограничение снапшота офсета: история, записанная в зоне +1,
/// читается клоком +2 (после перехода). Инстант 02:30Z 29 марта — 03:30
/// по +1 (день 28-го) и 04:30 по +2 (день 29-го): граница сдвинулась на
/// час и только в сутки перехода.
#[test]
fn dst_pin_boundary_shifts_by_the_offset_difference() {
    let ts = instant("2027-03-29", 2, 30);
    assert_eq!(
        StudyDay::containing(offset(1), ts).date(),
        day("2027-03-28")
    );
    assert_eq!(
        StudyDay::containing(offset(2), ts).date(),
        day("2027-03-29")
    );
    let far = instant("2027-04-10", 12, 0);
    assert_eq!(
        StudyDay::containing(offset(1), far),
        StudyDay::containing(offset(2), far)
    );
}
