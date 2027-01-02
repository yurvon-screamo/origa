//! Уровень пользователя по ступеням (uwuwu#3164). Заменяет `JlptProgress`.
//!
//! По категориям (слова с счётчиками, кандзи, грамматика) на каждую из
//! 16 ступеней хранятся числа выученных, «в работе» и всех чистых единиц.
//! Доля p(k) накопленная: выученные чистые единицы со ступенью не выше k,
//! делённые на все чистые единицы не выше k. Текущая ступень категории —
//! первая снизу вверх с долей ниже порога; общий уровень — наименьшая из
//! трёх. Пороги — решение владельца 02.01.2027: A1–B2 50 %, C1 40 %, C2 100 %
//! (C2 недостижим).
//!
//! Провод: та же колонка `jlpt_progress`. Новый клиент читает старую форму
//! (ключи `n5…n1`) как пустой прогресс и пересчитывает; старый клиент новую
//! форму не разбирает и откатывается в пустой прогресс своим
//! `unwrap_or_default` (`user_wire.rs`).

use serde::{Deserialize, Serialize};

use super::Step;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct CategoryProgress {
    pub learned: usize,
    /// Карты в работе («in progress» и «hard»): вторая заливка полосы,
    /// на текущую ступень не влияет.
    #[serde(default)]
    pub projected: usize,
    pub total: usize,
}

impl CategoryProgress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn percentage(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        (self.learned as f64 / self.total as f64) * 100.0
    }

    /// Процент с учётом карт в работе; всегда не меньше `percentage()`.
    pub fn projected_percentage(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        ((self.learned + self.projected) as f64 / self.total as f64) * 100.0
    }
}

/// Числа по ступеням: 16 значений в порядке шкалы.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct StepCounts {
    #[serde(default)]
    pub learned: Vec<u32>,
    #[serde(default)]
    pub projected: Vec<u32>,
    #[serde(default)]
    pub total: Vec<u32>,
}

impl StepCounts {
    pub fn zeros() -> Self {
        Self {
            learned: vec![0; Step::N],
            projected: vec![0; Step::N],
            total: vec![0; Step::N],
        }
    }

    pub fn from_totals(total: [usize; Step::N]) -> Self {
        Self::zeros().with_total(total)
    }

    pub fn with_total(mut self, total: [usize; Step::N]) -> Self {
        self.total = total.iter().map(|&value| value as u32).collect();
        self
    }

    fn normalize(&mut self) {
        for lane in [&mut self.learned, &mut self.projected, &mut self.total] {
            lane.resize(Step::N, 0);
            lane.truncate(Step::N);
        }
    }

    pub fn add_learned(&mut self, step: Step) {
        self.learned[step.index()] += 1;
    }

    pub fn add_projected(&mut self, step: Step) {
        self.projected[step.index()] += 1;
    }

    /// Суммы не выше ступени: `(выучено, в работе, всего)`. Укороченные
    /// полосы читаются как дополненные нулями.
    pub fn cumulative(&self, step: Step) -> (usize, usize, usize) {
        let end = step.index() + 1;
        let sum = |lane: &[u32]| lane.iter().take(end).map(|&value| value as usize).sum();
        (sum(&self.learned), sum(&self.projected), sum(&self.total))
    }

    /// Накопленная доля p(k) в процентах; 0 при пустом знаменателе.
    pub fn share(&self, step: Step) -> f64 {
        let (learned, _, total) = self.cumulative(step);
        if total == 0 {
            return 0.0;
        }
        learned as f64 / total as f64 * 100.0
    }

    pub fn projected_share(&self, step: Step) -> f64 {
        let (learned, projected, total) = self.cumulative(step);
        if total == 0 {
            return 0.0;
        }
        (learned + projected) as f64 / total as f64 * 100.0
    }

    /// Текущая ступень: первая снизу вверх с долей ниже порога.
    pub fn current_step(&self) -> Step {
        Step::ALL
            .iter()
            .copied()
            .find(|&step| self.share(step) < step.threshold_percent())
            .unwrap_or(Step::LAST)
    }

    /// Заполнение полосы: доля текущей ступени к её порогу, 0…100.
    pub fn track_percent(&self) -> f64 {
        let step = self.current_step();
        (self.share(step) / step.threshold_percent() * 100.0).clamp(0.0, 100.0)
    }

    pub fn track_projected_percent(&self) -> f64 {
        let step = self.current_step();
        (self.projected_share(step) / step.threshold_percent() * 100.0).clamp(0.0, 100.0)
    }

    /// Числа накоплением до текущей ступени — то, что показывает плитка.
    pub fn category_progress(&self) -> CategoryProgress {
        let (learned, projected, total) = self.cumulative(self.current_step());
        CategoryProgress {
            learned,
            projected,
            total,
        }
    }
}

/// Категории уровня: слова (включая счётчики), кандзи, грамматика.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProgressCategory {
    Words,
    Kanji,
    Grammar,
}

impl ProgressCategory {
    pub const ALL: [ProgressCategory; 3] = [
        ProgressCategory::Words,
        ProgressCategory::Kanji,
        ProgressCategory::Grammar,
    ];
}

/// Форма колонки: версия 2, по три полосы чисел на категорию.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct StepProgressData {
    pub v: u8,
    pub words: StepCounts,
    pub kanji: StepCounts,
    pub grammar: StepCounts,
}

pub const STEP_PROGRESS_VERSION: u8 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepProgress(StepProgressData);

impl Default for StepProgress {
    fn default() -> Self {
        Self::new()
    }
}

impl StepProgress {
    pub fn new() -> Self {
        Self::from_counts(
            StepCounts::zeros(),
            StepCounts::zeros(),
            StepCounts::zeros(),
        )
    }

    /// Новый прогресс из чисел по категориям; полосы приводятся к 16 значениям.
    pub fn from_counts(words: StepCounts, kanji: StepCounts, grammar: StepCounts) -> Self {
        let mut data = StepProgressData {
            v: STEP_PROGRESS_VERSION,
            words,
            kanji,
            grammar,
        };
        data.words.normalize();
        data.kanji.normalize();
        data.grammar.normalize();
        Self(data)
    }

    pub fn counts(&self, category: ProgressCategory) -> &StepCounts {
        match category {
            ProgressCategory::Words => &self.0.words,
            ProgressCategory::Kanji => &self.0.kanji,
            ProgressCategory::Grammar => &self.0.grammar,
        }
    }

    pub fn current_step_of(&self, category: ProgressCategory) -> Step {
        self.counts(category).current_step()
    }

    /// Общий уровень: наименьший из трёх шагов категорий.
    pub fn current_step(&self) -> Step {
        ProgressCategory::ALL
            .iter()
            .map(|category| self.current_step_of(*category))
            .min()
            .unwrap_or(Step::FIRST)
    }

    pub fn category_progress(&self, category: ProgressCategory) -> CategoryProgress {
        self.counts(category).category_progress()
    }
}

impl Serialize for StepProgress {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for StepProgress {
    /// Форма версии 2 читается; любая другая (старые ключи `n5…n1`,
    /// мусор) — пустой прогресс, приложение пересчитает его по контенту.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let parsed = serde_json::from_value::<StepProgressData>(value)
            .ok()
            .filter(|data| data.v == STEP_PROGRESS_VERSION)
            .map(|data| StepProgress::from_counts(data.words, data.kanji, data.grammar))
            .unwrap_or_else(StepProgress::new);
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Прогресс с равными тоталами `total` на каждой ступени и заданным
    /// числом выученных по ступеням (позиция = индекс ступени).
    fn with_learned(total: u32, learned: &[u32]) -> StepProgress {
        let mut words = StepCounts::zeros();
        words.total = vec![total; Step::N];
        for (index, &value) in learned.iter().enumerate() {
            words.learned[index] = value;
        }
        StepProgress::from_counts(words.clone(), words.clone(), words)
    }

    #[test]
    fn empty_progress_starts_at_first_step_with_empty_track() {
        let progress = StepProgress::new();
        assert_eq!(progress.current_step(), Step::A1_1);
        assert_eq!(
            progress
                .category_progress(ProgressCategory::Words)
                .percentage(),
            0.0
        );
    }

    #[test]
    fn step_is_the_first_one_below_its_threshold() {
        // One full third: p(A1-2) = 10/20 = 50 % ≥ 50 %, p(A1-3) = 33 % < 50 %.
        assert_eq!(with_learned(10, &[10]).current_step(), Step::A1_3);
        // Four full steps: p(B1-2) = 40/80 = 50 % ≥ 50 %, p(B1-3) = 44 % < 50 %.
        assert_eq!(
            with_learned(10, &[10, 10, 10, 10]).current_step(),
            Step::B1_3
        );
        // Five full steps: p(B2-1) = 50/100 = 50 % ≥ 50 %, p(B2-2) = 45 % < 50 %.
        assert_eq!(with_learned(10, &[10; 5]).current_step(), Step::B2_2);
        // 90 of 150 (60 %) over the first 14 steps opens C2 (C1 asks 40 %).
        let words = {
            let mut counts = StepCounts::zeros();
            counts.total = vec![10; 15];
            counts.learned[..9].fill(10);
            counts
        };
        let ninety = StepProgress::from_counts(words, StepCounts::zeros(), StepCounts::zeros());
        assert_eq!(ninety.current_step_of(ProgressCategory::Words), Step::C2);
    }

    #[test]
    fn c2_is_unreachable_and_zero_total_step_stays_current() {
        let fifteen = with_learned(10, &[10; 15]);
        assert_eq!(fifteen.current_step(), Step::C2);
        assert_eq!(
            fifteen.counts(ProgressCategory::Words).share(Step::C2),
            93.75
        );
        let full = with_learned(10, &[10; 16]);
        assert_eq!(
            full.current_step(),
            Step::C2,
            "C2 threshold 100 % holds the last step"
        );
        // The share is cumulative: empty later totals keep the share of the
        // last non-empty step (5 of 20 = 25 % holds A1-2), they do not cap.
        let mut words = StepCounts::from_totals([10, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        words.add_learned(Step::A1_1);
        words.learned[0] = 5;
        assert_eq!(words.current_step(), Step::A1_2);
    }

    #[test]
    fn overall_step_is_the_least_advanced_category() {
        let words = {
            let mut counts = StepCounts::zeros();
            counts.total = vec![10; Step::N];
            counts.learned[0] = 10;
            counts
        };
        let grammar = StepCounts::zeros();
        let progress = StepProgress::from_counts(words, StepCounts::zeros(), grammar);
        assert_eq!(
            progress.current_step_of(ProgressCategory::Words),
            Step::A1_3
        );
        assert_eq!(progress.current_step(), Step::A1_1);
    }

    #[test]
    fn track_is_drawn_against_the_threshold_of_the_current_step() {
        let progress = with_learned(10, &[4]);
        let words = progress.counts(ProgressCategory::Words);
        assert_eq!(words.current_step(), Step::A1_1);
        assert_eq!(words.track_percent(), 80.0);
        let view = words.category_progress();
        assert_eq!((view.learned, view.total), (4, 10));
        // Half of the first step learned opens the second one; its track
        // shows p(A1-2) = 25 % against 50 %.
        let five = with_learned(10, &[5]);
        let words = five.counts(ProgressCategory::Words);
        assert_eq!(words.current_step(), Step::A1_2);
        assert_eq!(words.track_percent(), 50.0);
    }

    #[test]
    fn projected_cards_fill_the_second_layer_without_moving_the_step() {
        let mut words = StepCounts::zeros();
        words.total = vec![10; Step::N];
        words.add_projected(Step::A1_1);
        words.add_projected(Step::A1_1);
        words.add_learned(Step::A1_1);
        let progress = StepProgress::from_counts(words, StepCounts::zeros(), StepCounts::zeros());
        let words = progress.counts(ProgressCategory::Words);
        assert_eq!(words.current_step(), Step::A1_1);
        assert_eq!(words.track_percent(), 20.0);
        assert_eq!(words.track_projected_percent(), 60.0);
        let view = progress.category_progress(ProgressCategory::Words);
        assert!(view.projected_percentage() >= view.percentage());
    }

    #[rstest]
    #[case::legacy_n5_form(r#"{"levels":{"N5":{"kanji":{"learned":1,"total":1},"words":{"learned":1,"total":1},"grammar":{"learned":1,"total":1}}}}"#)]
    #[case::plain_object(r#"{"n5":10}"#)]
    #[case::future_version(r#"{"v":3,"words":{"learned":[1],"projected":[0],"total":[1]}}"#)]
    #[case::empty_object(r#"{}"#)]
    fn wire_forms_other_than_v2_read_as_empty_progress(#[case] json: &str) {
        let parsed: StepProgress = serde_json::from_str(json).expect("reads without failing");
        assert_eq!(parsed, StepProgress::new());
    }

    #[test]
    fn wire_v2_roundtrips_and_normalizes_short_lanes() {
        let progress = with_learned(10, &[10, 3]);
        let json = serde_json::to_string(&progress).expect("serialize");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json");
        assert_eq!(value["v"], 2);
        assert!(value.get("levels").is_none());
        let back: StepProgress = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, progress);
        let short: StepProgress = serde_json::from_str(
            r#"{"v":2,"words":{"learned":[5],"projected":[],"total":[10,10]},"kanji":{},"grammar":{}}"#,
        )
        .expect("short lanes are padded");
        assert_eq!(short.counts(ProgressCategory::Words).learned.len(), Step::N);
        assert_eq!(short.current_step_of(ProgressCategory::Words), Step::A1_2);
    }
}
