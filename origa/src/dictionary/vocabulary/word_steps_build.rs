//! Сборка `dictionary/word_steps.json` из таблиц модели (uwuwu#3164,
//! LV-3164-2). Тонкая команда `utils build-word-steps` читает источники,
//! вся логика здесь и покрыта юнит-тестами.
//!
//! Источники: `steps_clef_e2.jsonl` (ступень, частотность, `excluded`),
//! `steps_v8.jsonl` (флаги `trash` и `search_only_form` — причина
//! исключения у слов без явной `excluded_reason`), `dictionary/chunk_*.json`
//! (написания словаря). Хвост словаря вне таблицы модели — `excluded` с
//! причиной `no_model_score` (решение владельца, комментарий 13183).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use super::word_steps::{NO_MODEL_SCORE, WordLevel, parse_model_step};
use crate::domain::{OrigaError, Step};

pub const CLEF_SOURCE: &str = "dictionaries/word_steps_clef_e2.jsonl";
pub const V8_SOURCE: &str = "dictionaries/word_steps_v8.jsonl";
pub const WORD_STEPS_FILE: &str = "dictionary/word_steps.json";

/// Причина исключения у слова модели без явной причины в таблице.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExclusionReason {
    SearchOnlyForm,
    Trash,
}

impl ExclusionReason {
    pub fn code(self) -> &'static str {
        match self {
            ExclusionReason::SearchOnlyForm => "search_only_form",
            ExclusionReason::Trash => "trash",
        }
    }
}

/// Счётчики сборки — их печатает команда и сверяет тест покрытия.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct WordStepsStats {
    pub surfaces: usize,
    pub clean: usize,
    pub excluded_model: usize,
    pub no_model_score: usize,
    pub without_freq: usize,
}

/// Чистые записи в порядке шкалы и убывания частотности (без частоты — в
/// конце, по написанию).
#[derive(Debug, Clone, PartialEq)]
pub struct CleanSurface {
    pub surface: String,
    pub step: Step,
    pub freq_z: Option<f64>,
}

pub struct WordStepsBuild {
    pub json: String,
    pub stats: WordStepsStats,
}

fn parse_error(reason: String) -> OrigaError {
    OrigaError::VocabularyParseError { reason }
}

fn jsonl(text: &str) -> Result<Vec<Value>, OrigaError> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).map_err(|e| parse_error(format!("jsonl row: {e}"))))
        .collect()
}

fn truthy(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// Собирает JSON таблицы. `chunk_texts` — тексты `dictionary/chunk_*.json`,
/// их ключи — все написания словаря.
pub fn build_word_steps(
    clef_jsonl: &str,
    v8_jsonl: &str,
    chunk_texts: &[&str],
) -> Result<WordStepsBuild, OrigaError> {
    let v8: BTreeMap<String, Value> = jsonl(v8_jsonl)?
        .into_iter()
        .filter_map(|row| {
            let word = row.get("word")?.as_str()?.to_string();
            Some((word, row))
        })
        .collect();

    let mut levels: BTreeMap<String, WordLevel> = BTreeMap::new();
    let mut stats = WordStepsStats::default();
    for row in jsonl(clef_jsonl)? {
        let word = row
            .get("word")
            .and_then(Value::as_str)
            .ok_or_else(|| parse_error("model row without word".to_string()))?;
        let label = row
            .get("step")
            .and_then(Value::as_str)
            .ok_or_else(|| parse_error(format!("model row {word} without step")))?;
        let excluded = truthy(&row, "excluded");
        let (step, _) = parse_model_step(label)
            .ok_or_else(|| parse_error(format!("model row {word}: unknown step {label}")))?;
        let freq_z = row
            .get("freq_z")
            .and_then(Value::as_f64)
            .map(|value| round3(value) as f32);
        let excluded_reason = if !excluded {
            None
        } else if let Some(reason) = row.get("excluded_reason").and_then(Value::as_str) {
            Some(reason.to_string())
        } else {
            let flags = v8.get(word);
            let reason = if flags.is_some_and(|f| truthy(f, "search_only_form")) {
                ExclusionReason::SearchOnlyForm
            } else if flags.is_some_and(|f| truthy(f, "trash")) {
                ExclusionReason::Trash
            } else {
                return Err(parse_error(format!(
                    "model row {word}: excluded without reason"
                )));
            };
            Some(reason.code().to_string())
        };
        if excluded {
            stats.excluded_model += 1;
        } else {
            stats.clean += 1;
            if freq_z.is_none() {
                stats.without_freq += 1;
            }
        }
        let step = if excluded { step.band_tail() } else { step };
        levels.insert(
            word.to_string(),
            WordLevel {
                step: Some(step),
                freq_z,
                excluded_reason,
            },
        );
    }

    for text in chunk_texts {
        let chunk: BTreeMap<String, Value> = serde_json::from_str(text)
            .map_err(|e| parse_error(format!("dictionary chunk: {e}")))?;
        for surface in chunk.keys() {
            levels.entry(surface.clone()).or_insert_with(|| {
                stats.no_model_score += 1;
                WordLevel {
                    step: None,
                    freq_z: None,
                    excluded_reason: Some(NO_MODEL_SCORE.to_string()),
                }
            });
        }
    }

    stats.surfaces = levels.len();
    let json =
        serde_json::to_string(&levels).map_err(|e| parse_error(format!("word_steps: {e}")))?;
    Ok(WordStepsBuild { json, stats })
}

/// Чистые написания готовой таблицы по ступени, частотные раньше редких.
pub fn clean_surfaces_by_step(
    table_json: &str,
) -> Result<BTreeMap<Step, Vec<CleanSurface>>, OrigaError> {
    let table: BTreeMap<String, WordLevel> = serde_json::from_str(table_json)
        .map_err(|e| parse_error(format!("word_steps.json: {e}")))?;
    let mut by_step: BTreeMap<Step, Vec<CleanSurface>> = BTreeMap::new();
    for (surface, level) in table {
        if let Some(step) = level.clean_step() {
            let freq_z = level.freq_z.map(f64::from);
            by_step.entry(step).or_default().push(CleanSurface {
                surface,
                step,
                freq_z,
            });
        }
    }
    for surfaces in by_step.values_mut() {
        surfaces.sort_by(|a, b| {
            match (a.freq_z, b.freq_z) {
                (Some(left), Some(right)) => right.total_cmp(&left),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
            .then_with(|| a.surface.cmp(&b.surface))
        });
    }
    Ok(by_step)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEF: &str = r#"{"word":"食べる","freq_z":1.23456,"excluded":false,"step":"A1-1"}
{"word":"あぁ","freq_z":1.6,"excluded":true,"excluded_reason":"pos_only_interjection","step":"A1*"}
{"word":"探す","freq_z":0.2,"excluded":true,"step":"A2*"}
{"word":"書く","freq_z":null,"excluded":true,"step":"B1*"}
{"word":"走る","excluded":false,"step":"B2-x"}
{"word":"読む","freq_z":-0.5,"excluded":false,"step":"C2"}"#;
    const V8: &str = r#"{"word":"探す","search_only_form":true,"trash":false}
{"word":"書く","search_only_form":false,"trash":true}"#;
    const CHUNKS: [&str; 2] = [
        r#"{"食べる":{},"あぁ":{},"探す":{},"走る":{},"読む":{},"東京":{}}"#,
        r#"{"書く":{},"二語":{}}"#,
    ];

    #[test]
    fn build_joins_table_with_dictionary_and_marks_tail() {
        let build = build_word_steps(CLEF, V8, &CHUNKS).expect("build");
        assert_eq!(
            build.stats,
            WordStepsStats {
                surfaces: 8,
                clean: 3,
                excluded_model: 3,
                no_model_score: 2,
                without_freq: 1,
            }
        );
        let table: BTreeMap<String, Value> = serde_json::from_str(&build.json).expect("json");
        assert_eq!(
            table["食べる"],
            serde_json::json!({"s":"A1-1","f":1.235,"x":null})
        );
        // Исключённые слова модели: третья ступень полосы + причина.
        assert_eq!(
            table["あぁ"],
            serde_json::json!({"s":"A1-3","f":1.6,"x":"pos_only_interjection"})
        );
        assert_eq!(
            table["探す"],
            serde_json::json!({"s":"A2-3","f":0.2,"x":"search_only_form"})
        );
        assert_eq!(
            table["書く"],
            serde_json::json!({"s":"B1-3","f":null,"x":"trash"})
        );
        // `-x`: чистое слово без частоты уходит в третью ступень полосы.
        assert_eq!(
            table["走る"],
            serde_json::json!({"s":"B2-3","f":null,"x":null})
        );
        // Хвост без оценки модели.
        assert_eq!(
            table["東京"],
            serde_json::json!({"s":null,"f":null,"x":"no_model_score"})
        );
    }

    #[test]
    fn build_is_deterministic_and_reads_back() {
        let first = build_word_steps(CLEF, V8, &CHUNKS).expect("build");
        let reversed: [&str; 2] = [CHUNKS[1], CHUNKS[0]];
        let second = build_word_steps(CLEF, V8, &reversed).expect("build");
        assert_eq!(first.json, second.json);
    }

    #[test]
    fn build_refuses_broken_sources() {
        assert!(build_word_steps("{", V8, &CHUNKS).is_err());
        let no_reason = r#"{"word":"探す","freq_z":0.2,"excluded":true,"step":"A2*"}"#;
        assert!(build_word_steps(no_reason, "", &CHUNKS).is_err());
        let bad_step = r#"{"word":"探す","excluded":false,"step":"N5"}"#;
        assert!(build_word_steps(bad_step, V8, &CHUNKS).is_err());
        assert!(build_word_steps(CLEF, V8, &["{"]).is_err());
    }

    #[test]
    fn clean_surfaces_are_sorted_by_step_then_frequency() {
        let build = build_word_steps(CLEF, V8, &CHUNKS).expect("build");
        let by_step = clean_surfaces_by_step(&build.json).expect("table");
        assert_eq!(by_step.len(), 3);
        assert_eq!(by_step[&Step::A1_1][0].surface, "食べる");
        assert_eq!(by_step[&Step::B2_3][0].freq_z, None);
        assert!(by_step.contains_key(&Step::C2));
        assert!(!by_step.contains_key(&Step::A1_3), "excluded stays out");
    }
}
