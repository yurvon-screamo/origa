//! Учебный день домена: один механизм границы дня для дневных лимитов,
//! дневной истории, дельт главной, «Изучали сегодня», графиков и первого
//! ревью руки знакомства.
//!
//! Учебный день открывается в 04:00 локального времени устройства
//! (решение владельца 29.12.2026, uwuwu#3349): сессия в 01:00 относится к
//! прошлому учебному дню, вечер и ночь после неё — один день. Компромисс с
//! Clean Architecture (первое вхождение `chrono::Local` в crate): Origa —
//! single-user клиент, локальная граница — продуктовое требование.
//! Ambient-зона изолирована в [`DayClock::ambient`]: граничные тесты не
//! зависят от ambient (явные офсеты и инстанты), инвариант-тесты
//! согласованы с прод-кодом через тот же конструктор.
//!
//! Хранимого ключа дня у данных нет: `DailyHistoryItem` хранит только
//! инстант, день айтема вычисляется при чтении из офсета процесса. Смена
//! таймзоны и переход летнего времени сдвигают границу (документированное
//! поведение), но каждый инстант всегда ровно в одном дне.

use std::ops::Sub;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};

/// Час открытия учебного дня по локальному времени. Единственная константа
/// границы дня в кодовой базе.
const DAY_START_HOUR: u32 = 4;

/// `naive` (a wall-clock time of `offset`) as a UTC instant. With a fixed
/// offset the conversion has no gap and no ambiguity: subtracting the offset
/// is the whole computation.
fn local_wall_time_to_utc(offset: FixedOffset, naive: NaiveDateTime) -> DateTime<Utc> {
    let shift = chrono::Duration::seconds(i64::from(offset.local_minus_utc()));
    DateTime::<Utc>::from_naive_utc_and_offset(naive - shift, Utc)
}

/// Учебный день: календарная дата локальных суток, в 04:00 которых день
/// открылся. Сессия в 01:00 3 января принадлежит дню со значением 2 января.
/// Порядок и арифметика дат — как у [`NaiveDate`] (`pred_opt`, `succ_opt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StudyDay(NaiveDate);

impl StudyDay {
    /// Учебный день, содержащий инстант `ts` в зоне `offset`. Чистая
    /// функция: локальное время раньше 04:00 относится к прошлым суткам.
    pub fn containing(offset: FixedOffset, ts: DateTime<Utc>) -> Self {
        let local = ts.with_timezone(&offset);
        let mut date = local.date_naive();
        if local.hour() < DAY_START_HOUR {
            // At the far end of the calendar no previous day exists; the
            // current date is kept, the boundary stays the closest valid one.
            date = date.pred_opt().unwrap_or(date);
        }
        Self(date)
    }

    /// Дата локальных суток, в 04:00 которых день открылся.
    pub fn date(self) -> NaiveDate {
        self.0
    }

    /// Инстант 04:00 локального времени, открывающий день.
    pub fn start(self, offset: FixedOffset) -> DateTime<Utc> {
        // `and_hms_opt` at 04:00 is valid for every `NaiveDate`.
        let boundary = self
            .0
            .and_hms_opt(DAY_START_HOUR, 0, 0)
            .unwrap_or_else(|| self.0.and_time(NaiveTime::MIN));
        local_wall_time_to_utc(offset, boundary)
    }

    /// Вчерашний учебный день; на минимальной дате календаря возвращает сам день.
    pub fn previous(self) -> Self {
        Self(self.0.pred_opt().unwrap_or(self.0))
    }
}

/// Число суток от `self` до `rhs` (отрицательное, когда `rhs` раньше).
impl Sub for StudyDay {
    type Output = chrono::Duration;

    fn sub(self, rhs: Self) -> Self::Output {
        self.0 - rhs.0
    }
}

/// Контекст вызова для читателей и писателей учебного дня: офсет зоны и
/// «сейчас». Правило для всех мест: айтем истории принадлежит дню
/// [`DayClock::day_of`], «сегодня» — равенство с [`DayClock::day`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayClock {
    offset: FixedOffset,
    now: DateTime<Utc>,
}

/// Оффсет локальной зоны процесса (WASM: зона браузера, native: зона ОС);
/// тот же источник, что [`DayClock::ambient`].
pub fn local_offset() -> FixedOffset {
    DayClock::ambient().offset()
}

impl DayClock {
    pub fn new(offset: FixedOffset, now: DateTime<Utc>) -> Self {
        Self { offset, now }
    }

    /// Контекст из локального времени: `ts` в зоне `offset`.
    pub fn local(offset: FixedOffset, ts: DateTime<FixedOffset>) -> Self {
        Self::new(offset, ts.with_timezone(&Utc))
    }

    pub fn offset(&self) -> FixedOffset {
        self.offset
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.now
    }

    /// Учебный день, в котором находится «сейчас» этого контекста.
    pub fn day(&self) -> StudyDay {
        self.day_of(self.now)
    }

    /// Учебный день инстанта `ts`.
    pub fn day_of(&self, ts: DateTime<Utc>) -> StudyDay {
        StudyDay::containing(self.offset, ts)
    }

    /// Контекст процесса: зона браузера (WASM, `chrono/wasmbind` через
    /// `js_sys`) или зона ОС. Единственный источник «сейчас» —
    /// `Local::now()`: и момент, и офсет берутся из него. Известное
    /// ограничение: офсет снапшотится на момент вызова — в день
    /// DST-перехода граница дня может сместиться до часа.
    pub fn ambient() -> Self {
        let local_now = chrono::Local::now();
        Self::new(*local_now.offset(), local_now.with_timezone(&Utc))
    }
}

/// UTC-инстант первого ревью карты закрытой руки знакомства: 04:00
/// локальных суток, когда рука уже «вчера», то есть 04:00 следующего
/// учебного дня за днём `now`. Чистая функция.
pub fn first_review_due(offset: FixedOffset, now: DateTime<Utc>) -> DateTime<Utc> {
    let day = StudyDay::containing(offset, now);
    // At the far end of the calendar no next day exists; the current
    // day is kept, the boundary stays the closest valid one.
    let next = day.0.succ_opt().unwrap_or(day.0);
    StudyDay(next).start(offset)
}

/// Полных суток от `now` до `target`, минимум 1: неполные сутки считаются
/// как целые («осталось ~N дней»).
/// Полных суток от `now` до `target`, минимум 1: неполные сутки считаются
/// как целые («осталось ~N дней»). Длительность, не граница дня.
pub fn whole_days_until(target: DateTime<Utc>, now: DateTime<Utc>) -> usize {
    let hours = target.signed_duration_since(now).num_hours();
    ((hours as f64) / 24.0).ceil().max(1.0) as usize
}

#[cfg(test)]
#[path = "local_day_tests.rs"]
mod tests;
