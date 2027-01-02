//! Шкала ступеней Origa (uwuwu#3164, LV-3164-1): 16 ступеней. Полосы
//! A1–C1 делятся на три частотные трети, C2 одной ступенью.
//!
//! `JapaneseLevel` остаётся типом цели экзамена и чужой разметки
//! (онбординг, сеты серий, MCP); ступень связана с ним только справочным
//! маппингом [`Step::approx_jlpt`] (LV-3164-6).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use super::value_objects::JapaneseLevel;

/// Сериализация — строкой `Display` (`A1-1`, `C2`), не именем варианта.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Step {
    A1_1,
    A1_2,
    A1_3,
    A2_1,
    A2_2,
    A2_3,
    B1_1,
    B1_2,
    B1_3,
    B2_1,
    B2_2,
    B2_3,
    C1_1,
    C1_2,
    C1_3,
    C2,
}

/// Полоса шкалы. Порядок объявления — порядок шкалы.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Band {
    A1,
    A2,
    B1,
    B2,
    C1,
    C2,
}

impl Band {
    /// Полоса по имени `A1`…`C2`.
    pub fn from_name(name: &str) -> Option<Band> {
        Self::ALL.into_iter().find(|band| band.to_string() == name)
    }

    pub const ALL: [Band; 6] = [Band::A1, Band::A2, Band::B1, Band::B2, Band::C1, Band::C2];

    /// Первая ступень полосы.
    pub fn first_step(self) -> Step {
        Step::ALL[self.first_index()]
    }

    fn first_index(self) -> usize {
        match self {
            Band::A1 => 0,
            Band::A2 => 3,
            Band::B1 => 6,
            Band::B2 => 9,
            Band::C1 => 12,
            Band::C2 => 15,
        }
    }
}

impl fmt::Display for Band {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Band::A1 => "A1",
            Band::A2 => "A2",
            Band::B1 => "B1",
            Band::B2 => "B2",
            Band::C1 => "C1",
            Band::C2 => "C2",
        };
        f.write_str(name)
    }
}

/// Треть внутри полосы: 1, 2 или 3; у C2 треть 0.
pub type Tier = u8;

impl Step {
    pub const ALL: [Step; 16] = [
        Step::A1_1,
        Step::A1_2,
        Step::A1_3,
        Step::A2_1,
        Step::A2_2,
        Step::A2_3,
        Step::B1_1,
        Step::B1_2,
        Step::B1_3,
        Step::B2_1,
        Step::B2_2,
        Step::B2_3,
        Step::C1_1,
        Step::C1_2,
        Step::C1_3,
        Step::C2,
    ];

    /// Число ступеней шкалы.
    pub const N: usize = 16;
    pub const FIRST: Step = Step::A1_1;
    pub const LAST: Step = Step::C2;

    /// Позиция на шкале: A1-1 = 0, C2 = 15.
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&step| step == self).unwrap_or(0)
    }

    pub fn band(self) -> Band {
        match self {
            Step::A1_1 | Step::A1_2 | Step::A1_3 => Band::A1,
            Step::A2_1 | Step::A2_2 | Step::A2_3 => Band::A2,
            Step::B1_1 | Step::B1_2 | Step::B1_3 => Band::B1,
            Step::B2_1 | Step::B2_2 | Step::B2_3 => Band::B2,
            Step::C1_1 | Step::C1_2 | Step::C1_3 => Band::C1,
            Step::C2 => Band::C2,
        }
    }

    pub fn tier(self) -> Tier {
        match self {
            Step::C2 => 0,
            step => (step.index() % 3 + 1) as Tier,
        }
    }

    /// Третья ступень полосы: сюда уходят слова полосы без замеренной
    /// частоты и исключённые слова модели (для сортировки и фильтров).
    pub fn band_tail(self) -> Step {
        match self {
            Step::C2 => Step::C2,
            _ => Step::ALL[self.band().first_index() + 2],
        }
    }

    /// Ступень полосы по номеру трети (1..=3).
    pub fn from_band_tier(band: Band, tier: Tier) -> Option<Step> {
        if !(1..=3).contains(&tier) {
            return None;
        }
        Some(Step::ALL[band.first_index() + tier as usize - 1])
    }

    /// Справочный маппинг для интерфейса: A1 ≈ N5, A2 ≈ N4, B1 ≈ N3,
    /// B2 ≈ N2, C1 и C2 ≈ N1.
    pub fn approx_jlpt(self) -> JapaneseLevel {
        match self.band() {
            Band::A1 => JapaneseLevel::N5,
            Band::A2 => JapaneseLevel::N4,
            Band::B1 => JapaneseLevel::N3,
            Band::B2 => JapaneseLevel::N2,
            Band::C1 | Band::C2 => JapaneseLevel::N1,
        }
    }

    /// Доля накопленной выученности, открывающая следующую ступень.
    /// Решение владельца 02.01.2027: A1–B2 по 50 %, C1 40 %, C2 100 %.
    pub fn threshold_percent(self) -> f64 {
        match self.band() {
            Band::A1 | Band::A2 | Band::B1 | Band::B2 => 50.0,
            Band::C1 => 40.0,
            Band::C2 => 100.0,
        }
    }

    /// Идентификатор сета ступени в нижнем регистре: `a1_1`, `c2`.
    pub fn set_suffix(self) -> String {
        self.to_string().to_lowercase().replace('-', "_")
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Step::A1_1 => "A1-1",
            Step::A1_2 => "A1-2",
            Step::A1_3 => "A1-3",
            Step::A2_1 => "A2-1",
            Step::A2_2 => "A2-2",
            Step::A2_3 => "A2-3",
            Step::B1_1 => "B1-1",
            Step::B1_2 => "B1-2",
            Step::B1_3 => "B1-3",
            Step::B2_1 => "B2-1",
            Step::B2_2 => "B2-2",
            Step::B2_3 => "B2-3",
            Step::C1_1 => "C1-1",
            Step::C1_2 => "C1-2",
            Step::C1_3 => "C1-3",
            Step::C2 => "C2",
        };
        f.write_str(name)
    }
}

impl Serialize for Step {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        name.parse()
            .map_err(|_| serde::de::Error::custom(format!("unknown step: {name}")))
    }
}

impl FromStr for Step {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|step| step.to_string() == s)
            .ok_or_else(|| format!("unknown step: {s}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_order_and_roundtrip() {
        let names: Vec<String> = Step::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(names.first().map(String::as_str), Some("A1-1"));
        assert_eq!(names.last().map(String::as_str), Some("C2"));
        for (index, step) in Step::ALL.iter().enumerate() {
            assert_eq!(step.index(), index);
            assert_eq!(step.to_string().parse::<Step>(), Ok(*step));
        }
        assert!("N5".parse::<Step>().is_err());
    }

    #[test]
    fn step_band_and_tier() {
        assert_eq!(Step::A1_1.band(), Band::A1);
        assert_eq!(Step::B2_3.band(), Band::B2);
        assert_eq!(Step::A1_2.tier(), 2);
        assert_eq!(Step::C1_3.tier(), 3);
        assert_eq!(Step::C2.band(), Band::C2);
        assert_eq!(Step::C2.tier(), 0);
        for step in Step::ALL {
            let expected = (step != Step::C2).then_some(step);
            assert_eq!(Step::from_band_tier(step.band(), step.tier()), expected);
        }
        assert_eq!(Step::from_band_tier(Band::A1, 4), None);
    }

    #[test]
    fn step_band_tail_is_third_tier() {
        assert_eq!(Step::A1_1.band_tail(), Step::A1_3);
        assert_eq!(Step::C1_2.band_tail(), Step::C1_3);
        assert_eq!(Step::C2.band_tail(), Step::C2);
    }

    #[test]
    fn step_approx_jlpt_mapping() {
        assert_eq!(Step::A1_3.approx_jlpt(), JapaneseLevel::N5);
        assert_eq!(Step::A2_1.approx_jlpt(), JapaneseLevel::N4);
        assert_eq!(Step::B1_2.approx_jlpt(), JapaneseLevel::N3);
        assert_eq!(Step::B2_3.approx_jlpt(), JapaneseLevel::N2);
        assert_eq!(Step::C1_1.approx_jlpt(), JapaneseLevel::N1);
        assert_eq!(Step::C2.approx_jlpt(), JapaneseLevel::N1);
    }

    #[test]
    fn step_thresholds_follow_owner_decision() {
        for step in [Step::A1_1, Step::A2_3, Step::B1_2, Step::B2_1] {
            assert_eq!(step.threshold_percent(), 50.0);
        }
        for step in [Step::C1_1, Step::C1_2, Step::C1_3] {
            assert_eq!(step.threshold_percent(), 40.0);
        }
        assert_eq!(Step::C2.threshold_percent(), 100.0);
    }

    #[test]
    fn step_serde_uses_display_names() {
        assert_eq!(
            serde_json::to_string(&Step::B2_3).expect("serialize"),
            "\"B2-3\""
        );
        assert_eq!(
            serde_json::from_str::<Step>("\"C2\"").expect("deserialize"),
            Step::C2
        );
        assert!(serde_json::from_str::<Step>("\"N5\"").is_err());
        assert!(serde_json::from_str::<Step>("\"B2_3\"").is_err());
        assert_eq!(Band::from_name("B1"), Some(Band::B1));
        assert_eq!(Band::from_name("N1"), None);
    }

    #[test]
    fn step_set_suffix_is_lowercase_underscored() {
        assert_eq!(Step::A1_1.set_suffix(), "a1_1");
        assert_eq!(Step::C2.set_suffix(), "c2");
    }
}
