//! Сеты ступеней (uwuwu#3164): `well_known_set/step_<id>.json` в формате
//! наборов JLPT (`content` по локалям, справочный `level`, `words` по
//! убыванию частотности). Объём одного файла ограничен
//! [`STEP_SET_MAX_WORDS`]; ступень длиннее режется на части по частотности,
//! id `step_<ступень>` у одной части и `step_<ступень>_<n>` у нескольких.
//! Число файлов выводится из данных, а не задается константой.

use std::collections::BTreeMap;

use serde::Serialize;

use super::Step;
use super::well_known_set::WellKnownSetMeta;
use crate::dictionary::vocabulary::word_steps_build::CleanSurface;

/// Идентификатор типа сета в метаданных (`set_type`).
pub const STEP_SET_TYPE: &str = "Step";

/// Потолок слов в одном файле сета (наибольший действующий `jlpt_n1` —
/// 3 416 слов).
pub const STEP_SET_MAX_WORDS: usize = 4_000;

/// Одна часть сета ступени.
#[derive(Debug, Clone, PartialEq)]
pub struct StepSet {
    pub step: Step,
    /// Номер части с 1; у однозначной записи id без номера.
    pub parts: usize,
    pub part: usize,
    pub words: Vec<String>,
}

impl StepSet {
    pub fn id(&self) -> String {
        step_set_id(self.step, self.parts, self.part)
    }

    pub fn word_count(&self) -> usize {
        self.words.len()
    }

    pub fn is_whole_step(&self) -> bool {
        self.parts == 1
    }
}

fn step_slug(step: Step) -> String {
    step.to_string().to_lowercase().replace('-', "_")
}

/// Тексты сета по локалям: `(язык, заголовок, описание)`.
fn set_texts(step: Step, part: Option<usize>) -> [(&'static str, String, String); 4] {
    let label = step.to_string();
    let part_ru = part.map(|p| format!(", часть {p}")).unwrap_or_default();
    let part_en = part.map(|p| format!(", part {p}")).unwrap_or_default();
    let part_ko = part.map(|p| format!(" {p}부")).unwrap_or_default();
    let part_vi = part.map(|p| format!(", phần {p}")).unwrap_or_default();
    [
        (
            "English",
            format!("Recommended words for step {label}{part_en}"),
            format!("Word list for Origa step {label}, most frequent first."),
        ),
        (
            "Russian",
            format!("Рекомендованные слова ступени {label}{part_ru}"),
            format!("Список слов ступени Origa {label}, частые раньше редких."),
        ),
        (
            "Korean",
            format!("{label} 단계 권장 단어{part_ko}"),
            format!("Origa {label} 단계 단어 목록, 자주 쓰는 단어부터."),
        ),
        (
            "Vietnamese",
            format!("Từ khuyến nghị cho trình độ {label}{part_vi}"),
            format!("Danh sách từ của bậc Origa {label}, từ phổ biến trước."),
        ),
    ]
}

/// Id сета: `step_a1_1` или `step_c2_3` (ступень, номер части).
pub fn step_set_id(step: Step, parts: usize, part: usize) -> String {
    if parts <= 1 {
        format!("step_{}", step_slug(step))
    } else {
        format!("step_{}_{}", step_slug(step), part)
    }
}

/// Все id сетов ступени: одной части или всех частей.
pub fn step_set_ids(step: Step, parts: usize) -> Vec<String> {
    (1..=parts.max(1))
        .map(|part| step_set_id(step, parts, part))
        .collect()
}

/// Режет чистые написания по ступеням на части не длиннее потолка. Вход
/// уже отсортирован по частотности ([`crate::dictionary::vocabulary::word_steps_build::clean_surfaces_by_step`]).
pub fn split_step_sets(by_step: BTreeMap<Step, Vec<CleanSurface>>) -> Vec<StepSet> {
    by_step
        .into_iter()
        .filter(|(_, surfaces)| !surfaces.is_empty())
        .flat_map(|(step, surfaces)| {
            let parts = surfaces.len().div_ceil(STEP_SET_MAX_WORDS);
            let words: Vec<Vec<String>> = surfaces
                .chunks(STEP_SET_MAX_WORDS)
                .map(|chunk| chunk.iter().map(|s| s.surface.clone()).collect())
                .collect();
            words
                .into_iter()
                .enumerate()
                .map(move |(index, words)| StepSet {
                    step,
                    parts,
                    part: index + 1,
                    words,
                })
        })
        .collect()
}

/// Число частей ступени: ceil(слов ступени / потолок), минимум одна.
pub fn parts_for_words(words: usize) -> usize {
    words.max(1).div_ceil(STEP_SET_MAX_WORDS)
}

#[derive(Serialize)]
struct SetContentLocale {
    title: String,
    description: String,
}

#[derive(Serialize)]
struct StepSetFile {
    content: BTreeMap<String, SetContentLocale>,
    level: String,
    words: Vec<String>,
}

/// Текст `well_known_set/<id>.json` в формате наборов JLPT.
pub fn step_set_json(set: &StepSet) -> Result<String, serde_json::Error> {
    let part = (set.parts > 1).then_some(set.part);
    let content = set_texts(set.step, part)
        .into_iter()
        .map(|(lang, title, description)| {
            (lang.to_string(), SetContentLocale { title, description })
        })
        .collect();
    serde_json::to_string(&StepSetFile {
        content,
        level: set.step.approx_jlpt().code().to_string(),
        words: set.words.clone(),
    })
}

/// Строка `well_known_sets_meta.json` для сета: `level` справочный.
pub fn step_set_meta(set: &StepSet) -> WellKnownSetMeta {
    let part = (set.parts > 1).then_some(set.part);
    let [en, ru, ko, vi] = set_texts(set.step, part);
    let texts = [en, ru, ko, vi].map(|(_, title, description)| (title, description));
    let [
        (title_en, desc_en),
        (title_ru, desc_ru),
        (title_ko, desc_ko),
        (title_vi, desc_vi),
    ] = texts;
    WellKnownSetMeta {
        id: set.id(),
        set_type: STEP_SET_TYPE.to_string(),
        level: set.step.approx_jlpt(),
        title_ru,
        title_en,
        desc_ru,
        desc_en,
        title_ko,
        desc_ko,
        title_vi,
        desc_vi,
        word_count: set.word_count(),
    }
}

/// Метаданные наборов с заменёнными строками сетов ступеней: прежние
/// записи `step_*` уходят, остальные остаются на местах, новые дописаны
/// в порядке шкалы и номера части.
pub fn merge_step_set_meta(meta_json: &str, sets: &[StepSet]) -> Result<String, serde_json::Error> {
    let mut meta: Vec<WellKnownSetMeta> = serde_json::from_str(meta_json)?;
    meta.retain(|entry| !entry.id.starts_with("step_"));
    meta.extend(sets.iter().map(step_set_meta));
    serde_json::to_string_pretty(&meta)
}

/// Метаданные типов с типом `Step` (подписи четырёх локалей).
pub fn with_step_type(types_json: &str) -> Result<String, serde_json::Error> {
    let mut types: crate::domain::well_known_set::TypesMeta = serde_json::from_str(types_json)?;
    if !types.types.iter().any(|t| t.id == STEP_SET_TYPE) {
        types.types.push(crate::domain::well_known_set::TypeMeta {
            id: STEP_SET_TYPE.to_string(),
            label_ru: "Ступени Origa".to_string(),
            label_en: "Origa steps".to_string(),
        });
    }
    serde_json::to_string_pretty(&types)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surfaces(step: Step, count: usize) -> (Step, Vec<CleanSurface>) {
        (
            step,
            (0..count)
                .map(|index| CleanSurface {
                    surface: format!("{index}"),
                    step,
                    freq_z: Some(count as f64 - index as f64),
                })
                .collect(),
        )
    }

    #[test]
    fn set_ids_carry_step_and_part_only_when_split() {
        assert_eq!(step_set_id(Step::A1_1, 1, 1), "step_a1_1");
        assert_eq!(step_set_id(Step::C2, 8, 3), "step_c2_3");
        assert_eq!(step_set_ids(Step::C2, 8).len(), 8);
        assert_eq!(step_set_ids(Step::A1_1, 0), vec!["step_a1_1".to_string()]);
    }

    #[test]
    fn split_cuts_long_steps_and_keeps_short_whole() {
        let mut by_step = BTreeMap::new();
        let (a1, a1_words) = surfaces(Step::A1_1, 10);
        by_step.insert(a1, a1_words);
        let (c2, c2_words) = surfaces(Step::C2, 9_001);
        by_step.insert(c2, c2_words);
        by_step.insert(Step::B1_1, vec![]);
        let sets = split_step_sets(by_step);
        assert_eq!(sets.len(), 4, "пустая ступень B1-1 файла не даёт");
        assert_eq!(sets[0].id(), "step_a1_1");
        assert_eq!(sets[1].id(), "step_c2_1");
        assert_eq!(sets[1].word_count(), STEP_SET_MAX_WORDS);
        assert_eq!(sets[3].id(), "step_c2_3");
        assert_eq!(sets[3].word_count(), 1_001);
        assert!(
            sets.iter()
                .all(|set| set.word_count() <= STEP_SET_MAX_WORDS)
        );
        assert_eq!(parts_for_words(4_000), 1);
        assert_eq!(parts_for_words(4_001), 2);
        assert_eq!(parts_for_words(28_160), 8);
        assert_eq!(parts_for_words(0), 1);
    }

    #[test]
    fn file_keeps_jlpt_set_shape_and_frequency_order() {
        let sets = split_step_sets([surfaces(Step::A2_2, 3)].into_iter().collect());
        let json: serde_json::Value =
            serde_json::from_str(&step_set_json(&sets[0]).expect("json")).expect("value");
        assert_eq!(json["level"], "N4");
        assert_eq!(json["words"], serde_json::json!(["0", "1", "2"]));
        assert_eq!(
            json["content"]["Russian"]["title"],
            "Рекомендованные слова ступени A2-2"
        );
        assert_eq!(json["content"]["Korean"]["title"], "A2-2 단계 권장 단어");
    }

    #[test]
    fn meta_merge_replaces_only_step_entries_and_adds_the_type() {
        let sets = split_step_sets([surfaces(Step::A1_1, 3)].into_iter().collect());
        let old = r#"[{"id":"jlpt_n5","set_type":"Jlpt","level":"N5","title_ru":"а","title_en":"a","desc_ru":"б","desc_en":"b","word_count":1},
                       {"id":"step_a1_1","set_type":"Step","level":"N5","title_ru":"старая","title_en":"old","desc_ru":"","desc_en":"","word_count":9}]"#;
        let merged: serde_json::Value =
            serde_json::from_str(&merge_step_set_meta(old, &sets).expect("merge")).expect("value");
        assert_eq!(merged.as_array().map(Vec::len), Some(2));
        assert_eq!(merged[0]["id"], "jlpt_n5");
        assert_eq!(merged[1]["word_count"], 3);

        let types = r#"{"types":[{"id":"Jlpt","label_ru":"JLPT","label_en":"JLPT"}]}"#;
        let with_type = with_step_type(types).expect("types");
        let twice = with_step_type(&with_type).expect("types again");
        assert_eq!(with_type, twice, "idempotent");
        assert!(twice.contains("\"Origa steps\""));
    }

    #[test]
    fn meta_names_step_type_and_reference_level() {
        let mut by_step = BTreeMap::new();
        let (c1, c1_words) = surfaces(Step::C1_1, 4_100);
        by_step.insert(c1, c1_words);
        let sets = split_step_sets(by_step);
        let meta = step_set_meta(&sets[1]);
        assert_eq!(meta.id, "step_c1_1_2");
        assert_eq!(meta.set_type, "Step");
        assert_eq!(meta.level, Step::C1_1.approx_jlpt());
        assert_eq!(meta.word_count, 100);
        assert_eq!(meta.title_en, "Recommended words for step C1-1, part 2");
        assert_eq!(meta.title_ru, "Рекомендованные слова ступени C1-1, часть 2");
        assert_eq!(meta.title_ko, "C1-1 단계 권장 단어 2부");
        assert_eq!(meta.title_vi, "Từ khuyến nghị cho trình độ C1-1, phần 2");
    }
}
