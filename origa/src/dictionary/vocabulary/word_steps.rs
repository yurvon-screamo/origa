//! Ступени слов (uwuwu#3164, LV-3164-2, LV-3164-9): отдельный файл CDN
//! `dictionary/word_steps.json`, написание → запись `{s, f, x}`.
//!
//! Файл живёт вне rkyv-блоба `vocabulary.rkyv` осознанно: старый клиент
//! его не запрашивает и не ломается. Два файла таблицы модели
//! (`steps_clef_e2.jsonl`, `steps_v8.jsonl`) собирает команда
//! `utils build-word-steps`; клиент читает только готовый JSON.
//!
//! Единица уровня — идентичность по замороженной таблице `WORD_ALIASES`,
//! не написание (правило контура идентичности плана #3164).

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::domain::{Band, OrigaError, Step, variants_of, word_key};

/// Причина `excluded` у написания вне таблицы модели (решение владельца,
/// комментарий 13183).
pub const NO_MODEL_SCORE: &str = "no_model_score";

/// Ступень и частотность одного написания.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WordLevel {
    /// Ступень; у исключённого слова модели — третья ступень его полосы
    /// (для сортировки и фильтров), у хвоста без оценки — `None`.
    #[serde(rename = "s")]
    pub step: Option<Step>,
    /// Частотность `freq_z`, округлённая до 3 знаков.
    #[serde(rename = "f")]
    pub freq_z: Option<f32>,
    /// Причина `excluded`; `None` у чистых слов.
    #[serde(rename = "x")]
    pub excluded_reason: Option<String>,
}

impl WordLevel {
    pub fn is_clean(&self) -> bool {
        self.excluded_reason.is_none()
    }

    /// Ступень чистого написания; `None` у исключённых и без ступени.
    pub fn clean_step(&self) -> Option<Step> {
        if self.is_clean() { self.step } else { None }
    }
}

static WORD_STEPS: OnceLock<WordStepTable> = OnceLock::new();
static EMPTY_STEPS: OnceLock<WordStepTable> = OnceLock::new();

/// Таблица ступеней написаний.
#[derive(Debug, Default)]
pub struct WordStepTable {
    levels: HashMap<Box<str>, WordLevel>,
}

impl WordStepTable {
    pub fn parse(json: &str) -> Result<Self, OrigaError> {
        let parsed: HashMap<String, WordLevel> =
            serde_json::from_str(json).map_err(|e| OrigaError::VocabularyParseError {
                reason: format!("Failed to parse word_steps.json: {e}"),
            })?;
        Ok(Self {
            levels: parsed
                .into_iter()
                .map(|(surface, level)| (surface.into_boxed_str(), level))
                .collect(),
        })
    }

    pub fn len(&self) -> usize {
        self.levels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &WordLevel)> {
        self.levels
            .iter()
            .map(|(surface, level)| (&**surface, level))
    }

    pub fn level(&self, surface: &str) -> Option<&WordLevel> {
        self.levels.get(surface)
    }

    /// Ступень идентичности по правилу плана: ступень канонического
    /// написания ключа, если оно чистое; иначе наименьшая по шкале ступень
    /// среди чистых написаний семьи; семья без чистых написаний — без ступени.
    pub fn identity_step(&self, surface: &str) -> Option<Step> {
        let canonical = word_key(surface);
        let canonical = canonical.as_str();
        if let Some(step) = self.level(canonical).and_then(WordLevel::clean_step) {
            return Some(step);
        }
        variants_of(canonical)
            .filter_map(|variant| self.level(variant).and_then(WordLevel::clean_step))
            .min()
    }
}

/// Устанавливает таблицу из JSON `dictionary/word_steps.json`.
pub fn init_word_steps(json: &str) -> Result<(), OrigaError> {
    let table = WordStepTable::parse(json)?;
    WORD_STEPS
        .set(table)
        .map_err(|_| OrigaError::VocabularyParseError {
            reason: "Failed to set word steps".to_string(),
        })
}

pub fn is_word_steps_loaded() -> bool {
    WORD_STEPS.get().is_some()
}

/// Таблица; пустая, пока не установлена.
pub fn word_steps() -> &'static WordStepTable {
    WORD_STEPS
        .get()
        .unwrap_or_else(|| EMPTY_STEPS.get_or_init(WordStepTable::default))
}

/// Ступень написания; `None`, когда написания нет в таблице.
pub fn word_level(surface: &str) -> Option<&'static WordLevel> {
    WORD_STEPS.get()?.level(surface)
}

/// Ступень идентичности по установленной таблице (правило —
/// [`WordStepTable::identity_step`]).
pub fn identity_step(surface: &str) -> Option<Step> {
    WORD_STEPS.get()?.identity_step(surface)
}

/// Разбирает метку ступени таблицы модели: суффикс `*` значит `excluded`,
/// суффикс `-x` — чистое слово полосы без замеренной частоты (уходит в
/// третью ступень полосы). Возвращает `(ступень, исключено)`.
pub fn parse_model_step(label: &str) -> Option<(Step, bool)> {
    let (label, excluded) = match label.strip_suffix('*') {
        Some(rest) => (rest, true),
        None => (label, false),
    };
    if let Some(step) = Step::from_str(label).ok() {
        return Some((step, excluded));
    }
    // Метка полосы без трети (`A1*`, `B2-x`): третья ступень полосы.
    let name = label.strip_suffix("-x").unwrap_or(label);
    Band::from_name(name).map(|band| (band.first_step().band_tail(), excluded))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> WordStepTable {
        WordStepTable::parse(
            r#"{"食べる":{"s":"A1-2","f":1.5,"x":null},
                "あぁ":{"s":"A1-3","f":null,"x":"pos_only_interjection"},
                "茶色い":{"s":"B1-2","f":0.5,"x":null},
                "黄色い":{"s":"B1-3","f":0.5,"x":"search_only_form"},
                "黄色":{"s":"B1-1","f":0.5,"x":null}}"#,
        )
        .expect("fixture parses")
    }

    #[test]
    fn parse_model_step_handles_table_markers() {
        assert_eq!(parse_model_step("A1-1"), Some((Step::A1_1, false)));
        assert_eq!(parse_model_step("C2"), Some((Step::C2, false)));
        assert_eq!(parse_model_step("C1*"), Some((Step::C1_3, true)));
        assert_eq!(parse_model_step("B2-x"), Some((Step::B2_3, false)));
        assert_eq!(parse_model_step("A1*"), Some((Step::A1_3, true)));
        assert_eq!(parse_model_step("C2*"), Some((Step::C2, true)));
        assert_eq!(parse_model_step("N5"), None);
    }

    #[test]
    fn table_reads_fields_and_cleanliness() {
        let table = table();
        assert_eq!(table.len(), 5);
        let (Some(clean), Some(excluded)) = (table.level("食べる"), table.level("あぁ"))
        else {
            panic!("fixture surfaces must be in the table");
        };
        assert_eq!(clean.clean_step(), Some(Step::A1_2));
        assert_eq!(clean.freq_z, Some(1.5));
        assert_eq!(excluded.step, Some(Step::A1_3));
        assert_eq!(excluded.clean_step(), None);
        assert_eq!(
            excluded.excluded_reason.as_deref(),
            Some("pos_only_interjection")
        );
        assert!(table.level("ない言葉").is_none());
    }

    #[test]
    fn table_rejects_broken_json() {
        assert!(WordStepTable::parse("{").is_err());
        assert!(WordStepTable::parse(r#"{"x":{"s":"N5"}}"#).is_err());
        assert!(WordStepTable::default().is_empty());
    }

    // WORD_ALIASES: 茶色 → 茶色い, 黄色 → 黄色い (каноническая форма — い-форма).
    #[test]
    fn identity_step_follows_canonical_then_lowest_clean_variant() {
        let table = table();
        assert_eq!(table.identity_step("食べる"), Some(Step::A1_2));
        // Каноническое написание чистое: исключённый вариант не мешает.
        assert_eq!(table.identity_step("茶色"), Some(Step::B1_2));
        // Каноническое написание исключено: берём чистый вариант семьи.
        assert_eq!(table.identity_step("黄色い"), Some(Step::B1_1));
        assert_eq!(table.identity_step("黄色"), Some(Step::B1_1));
        // Семья без чистых написаний и пустая таблица — без ступени.
        assert_eq!(table.identity_step("ない言葉"), None);
        assert_eq!(WordStepTable::default().identity_step("食べる"), None);
    }

    #[test]
    fn identity_step_picks_lowest_step_when_variants_differ() {
        let json = r#"{"黄色い":{"s":"B1-3","f":0.5,"x":"search_only_form"},
                        "黄色":{"s":"B1-2","f":0.5,"x":null}}"#;
        let table = WordStepTable::parse(json).expect("fixture parses");
        assert_eq!(table.identity_step("黄色い"), Some(Step::B1_2));
    }
}
