//! Локальная граница суток для дневных сущностей домена.
//!
//! Дневные лимиты, дневная история и отметка «знаю» живут в календарных
//! днях пользователя: полночь границы — локальная, не UTC. Компромисс с
//! Clean Architecture (первое вхождение `chrono::Local` в crate): Origa —
//! single-user клиент, локальная полночь — продуктовое требование.
//! Ambient-зона изолирована в этом модуле ([`local_offset`],
//! [`local_date`], [`today_start`]): граничные тесты не зависят от
//! ambient (явные `FixedOffset`/`today_start`), инвариант-тесты
//! согласованы с прод-кодом через общий ambient-источник.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};

/// `naive` (a wall-clock time of `offset`) as a UTC instant. With a fixed
/// offset the conversion has no gap and no ambiguity: subtracting the offset
/// is the whole computation.
fn local_wall_time_to_utc(offset: FixedOffset, naive: NaiveDateTime) -> DateTime<Utc> {
    let shift = chrono::Duration::seconds(i64::from(offset.local_minus_utc()));
    DateTime::<Utc>::from_naive_utc_and_offset(naive - shift, Utc)
}

/// UTC-инстант полуночи локальных суток, содержащих `now`, в зоне `offset`.
/// Чистая функция: детерминирована, тестируема с фиксированным офсетом.
pub fn start_of_day(offset: FixedOffset, now: DateTime<Utc>) -> DateTime<Utc> {
    let local_date = now.with_timezone(&offset).date_naive();
    local_wall_time_to_utc(offset, local_date.and_time(NaiveTime::MIN))
}

/// Час границы учебного дня: рука, закрытая раньше четырёх утра
/// локально, относится к прошлому учебному дню.
const DAY_BOUNDARY_HOUR: u32 = 4;

/// UTC-инстант первого ревью карты закрытой руки знакомства: 04:00
/// локальных суток, когда рука уже «вчера». Локальное время `now` раньше
/// 04:00 относится к прошлому учебному дню — сид на 04:00 этих же суток;
/// иначе — 04:00 следующих локальных суток. Чистая функция.
pub fn first_review_due(offset: FixedOffset, now: DateTime<Utc>) -> DateTime<Utc> {
    let local_now = now.with_timezone(&offset);
    let mut day = local_now.date_naive();
    if local_now.hour() >= DAY_BOUNDARY_HOUR {
        // At the far end of the calendar no next day exists; the current
        // day is kept, the boundary stays the closest valid one.
        if let Some(next) = day.succ_opt() {
            day = next;
        }
    }
    let boundary = day
        .and_hms_opt(DAY_BOUNDARY_HOUR, 0, 0)
        .unwrap_or_else(|| day.and_time(NaiveTime::MIN));
    local_wall_time_to_utc(offset, boundary)
}

/// Оффсет локальной зоны процесса. WASM: зона браузера (`chrono/wasmbind`
/// через `js_sys`); native: зона ОС. Известное ограничение: офсет
/// снапшотится на момент вызова — в день DST-перехода граница суток
/// может сместиться до часа (для зон без DST, как RU/JP, нерелевантно).
pub fn local_offset() -> FixedOffset {
    *chrono::Local::now().offset()
}

/// Старт текущих локальных суток как UTC-инстант. Единственный источник
/// «сейчас» — `Local::now()`: и момент, и офсет берутся из него.
pub fn today_start() -> DateTime<Utc> {
    let local_now = chrono::Local::now();
    start_of_day(*local_now.offset(), local_now.with_timezone(&Utc))
}

/// Локальная календарная дата инстанта в зоне процесса. Ключ объединения
/// дневных айтемов при кросс-девайсном merge.
pub fn local_date(ts: DateTime<Utc>) -> NaiveDate {
    ts.with_timezone(&chrono::Local).date_naive()
}

/// Полных суток от `now` до `target`, минимум 1: неполные сутки считаются
/// как целые («осталось ~N дней»).
pub fn whole_days_until(target: DateTime<Utc>, now: DateTime<Utc>) -> usize {
    let hours = target.signed_duration_since(now).num_hours();
    ((hours as f64) / 24.0).ceil().max(1.0) as usize
}

#[cfg(test)]
mod tests {
    #[test]
    fn whole_days_round_up_with_a_floor_of_one() {
        use super::whole_days_until;
        use chrono::TimeZone;

        let now = Utc.with_ymd_and_hms(2026, 9, 20, 12, 0, 0).unwrap();
        let at = |days: i64, hour: u32| {
            now + Duration::days(days) + chrono::Duration::hours(i64::from(hour))
        };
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

    use super::*;
    use chrono::{Duration, NaiveTime, TimeZone, Timelike};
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

    #[rstest]
    // Москва +3: 01:30 локально 20-го (22:30Z 19-го) → полночь 19-го 21:00Z
    #[case::moscow_after_local_midnight(
        offset(3),
        instant("2026-09-19", 22, 30),
        instant("2026-09-19", 21, 0)
    )]
    // Кирибати +14: 05:00 локально 20-го (15:00Z 19-го) → полночь 19-го 10:00Z
    #[case::easternmost_zone(
        offset(14),
        instant("2026-09-19", 15, 0),
        instant("2026-09-19", 10, 0)
    )]
    // Самоа −11: 08:00 локально 19-го (19:00Z 19-го) → полночь 19-го 11:00Z
    #[case::westernmost_zone(
        offset(-11),
        instant("2026-09-19", 19, 0),
        instant("2026-09-19", 11, 0),
    )]
    // UTC: полночь суток — сам инстант суток
    #[case::utc_zone(offset(0), instant("2026-09-20", 6, 15), instant("2026-09-20", 0, 0))]
    fn start_of_day_returns_local_midnight_as_utc_instant(
        #[case] offset: FixedOffset,
        #[case] now: DateTime<Utc>,
        #[case] expected: DateTime<Utc>,
    ) {
        assert_eq!(start_of_day(offset, now), expected);
    }

    #[rstest]
    // +09: 23:00 локально 28-го (14:00Z) → 04:00 29-го (19:00Z 28-го)
    #[case::evening_hand(offset(9), instant("2026-12-28", 14, 0), instant("2026-12-28", 19, 0))]
    // +09: 09:00 локально 28-го (00:00Z) → 04:00 29-го, не 28-го
    #[case::morning_hand(offset(9), instant("2026-12-28", 0, 0), instant("2026-12-28", 19, 0))]
    // +09: 01:00 локально 29-го (16:00Z 28-го) → 04:00 29-го (19:00Z 28-го)
    #[case::past_midnight_hand(
        offset(9),
        instant("2026-12-28", 16, 0),
        instant("2026-12-28", 19, 0)
    )]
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
    }

    #[rstest]
    #[case::moscow(offset(3))]
    #[case::kiribati(offset(14))]
    #[case::samoa(offset(-11))]
    #[case::utc(offset(0))]
    fn start_of_day_bounds_instant_within_its_local_day(#[case] offset: FixedOffset) {
        let now = Utc::now();

        let start = start_of_day(offset, now);

        assert!(start <= now, "day start must not be after `now`");
        assert!(
            now - start < Duration::hours(24),
            "`now` must fall within the day started at `start`"
        );
        assert_eq!(
            start.with_timezone(&offset).date_naive(),
            now.with_timezone(&offset).date_naive(),
            "day start and `now` must share the local calendar date"
        );
        assert_eq!(
            start.with_timezone(&offset).num_seconds_from_midnight(),
            0,
            "day start must be local midnight"
        );
    }
}
