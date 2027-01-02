use std::{collections::HashMap, sync::OnceLock};

use serde::{Deserialize, Serialize, de};
use tracing::debug;

use crate::domain::{JapaneseLevel, NativeLanguage, OrigaError, Step};

fn deserialize_string_or_vec<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: de::Deserializer<'de>,
{
    struct StringOrVec;

    impl<'de> de::Visitor<'de> for StringOrVec {
        type Value = Vec<String>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a string or an array of strings")
        }

        fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
            Ok(vec![value.to_string()])
        }

        fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut values = Vec::new();
            while let Some(value) = seq.next_element::<String>()? {
                values.push(value);
            }
            Ok(values)
        }
    }

    deserializer.deserialize_any(StringOrVec)
}

pub static KANJI_DICTIONARY: OnceLock<KanjiDatabase> = OnceLock::new();

#[derive(Clone, Serialize, Deserialize)]
pub struct KanjiData {
    pub kanji_json: String,
}

pub fn init_kanji(data: KanjiData) -> Result<(), OrigaError> {
    if is_kanji_loaded() {
        return Ok(());
    }

    let db = KanjiDatabase::from_json(&data.kanji_json)?;
    KANJI_DICTIONARY.set(db).ok();
    Ok(())
}

pub fn is_kanji_loaded() -> bool {
    KANJI_DICTIONARY.get().is_some()
}

pub fn get_kanji_info(kanji: &str) -> Result<&'static KanjiInfo, OrigaError> {
    let db = KANJI_DICTIONARY.get();
    if db.is_none() {
        debug!(kanji = %kanji, "Kanji dictionary not loaded");
    }
    db.ok_or(OrigaError::KradfileError {
        reason: "Kanji dictionary not loaded".to_string(),
    })?
    .get_kanji_info(kanji)
}

/// Кандзи ступени Origa; пусто, пока словарь не загружен или не размечен.
pub fn get_kanji_by_step(step: Step) -> Vec<&'static KanjiInfo> {
    KANJI_DICTIONARY
        .get()
        .map_or_else(Vec::new, |db| db.get_kanji_by_step(step))
}

pub fn get_kanji_list(level: &JapaneseLevel) -> Vec<&'static KanjiInfo> {
    KANJI_DICTIONARY
        .get()
        .map(|db| db.get_kanji_list(level))
        .unwrap_or_default()
}

pub fn get_all_kanji() -> Vec<char> {
    KANJI_DICTIONARY
        .get()
        .map(|db| db.all_kanji())
        .unwrap_or_default()
}

/// Comparator that orders kanji by perceived learning difficulty.
///
/// Primary key: number of tiles the kanji is cut into (ascending, 0 and 1
/// tiles both count as 1) — fewer parts are introduced first; until the
/// components dictionary is loaded every kanji counts as 1 tile. Secondary
/// key: `used_in` frequency (descending) — among kanji with the same tile
/// count, the most frequently used ones come first because
/// they pay back the learning effort sooner. `Iterator::sort_by` is stable,
/// so kanji equal on both keys keep their source order.
pub fn kanji_difficulty_cmp(a: &KanjiInfo, b: &KanjiInfo) -> std::cmp::Ordering {
    difficulty_cmp(a, b, tile_count(a), tile_count(b))
}

fn difficulty_cmp(
    a: &KanjiInfo,
    b: &KanjiInfo,
    a_tiles: usize,
    b_tiles: usize,
) -> std::cmp::Ordering {
    a_tiles
        .cmp(&b_tiles)
        .then_with(|| b.used_in().cmp(&a.used_in()))
}

/// Primary difficulty key of a kanji: [`kanji_difficulty_cmp`] sorts by it.
pub fn kanji_difficulty_key(info: &KanjiInfo) -> usize {
    tile_count(info)
}

/// 1 for a kanji without tiles and before the components dictionary is
/// loaded, else the number of its tiles.
fn tile_count(info: &KanjiInfo) -> usize {
    crate::dictionary::kanji_components::kanji_tiles(info.kanji())
        .len()
        .max(1)
}

/// A kanji reading is considered "rare" when it is demonstrated by at most this
/// many words in the JmdictFurigana corpus. Readings at or below this threshold
/// are filtered out of kanji reading quizzes and visually de-emphasised in the
/// UI. See `scripts/analyze_reading_frequencies.py` for the empirical basis.
pub const RARE_READING_MAX_FREQ: u32 = 5;

/// Sorts a slice of `KanjiInfo` references in place by learning difficulty.
///
/// See [`kanji_difficulty_cmp`] for the ordering rules.
pub fn sort_by_difficulty(list: &mut [&KanjiInfo]) {
    // `slice::sort_by` on `[&KanjiInfo]` passes `&&KanjiInfo` to the comparator;
    // dereference once to match `kanji_difficulty_cmp`'s `&KanjiInfo` signature.
    list.sort_by(|a, b| kanji_difficulty_cmp(a, b));
}

#[derive(Clone)]
pub struct KanjiDatabase {
    kanji_map: HashMap<String, KanjiInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PopularWord {
    word: String,
    translation: String,
}

impl PopularWord {
    pub fn new(word: String, translation: String) -> Self {
        Self { word, translation }
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    pub fn translation(&self) -> &str {
        &self.translation
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KanjiInfo {
    kanji: char,
    jlpt: JapaneseLevel,
    /// Ступень Origa (uwuwu#3164): поле `step` корпуса, `None` у корпуса
    /// без разметки.
    step: Option<Step>,
    used_in: u32,
    description_ru: Vec<String>,
    description_en: Vec<String>,
    description_ko: Vec<String>,
    description_vi: Vec<String>,
    popular_words: Vec<String>,
    on_readings: Vec<String>,
    kun_readings: Vec<String>,
    /// Per-reading corpus frequency (key = reading exactly as it appears in
    /// `on_readings`/`kun_readings`, value = number of JmdictFurigana words
    /// that demonstrate this reading for this kanji).
    ///
    /// Populated by `scripts/enrich_kanji_reading_frequencies.py`. Absent in
    /// legacy kanji.json (treated as "no frequency data" → no reading is
    /// considered rare, see [`is_rare_reading`]).
    #[serde(default)]
    reading_frequencies: HashMap<String, u32>,
}

impl KanjiInfo {
    pub fn kanji(&self) -> char {
        self.kanji
    }

    pub fn jlpt(&self) -> &JapaneseLevel {
        &self.jlpt
    }

    pub fn step(&self) -> Option<Step> {
        self.step
    }

    pub fn used_in(&self) -> u32 {
        self.used_in
    }
    pub fn description(&self, lang: &NativeLanguage) -> String {
        self.descriptions(lang).join(", ")
    }

    pub fn descriptions(&self, lang: &NativeLanguage) -> &[String] {
        // Legacy data without `_ko`/`_vi` fields falls back to English, then
        // to Russian (same chain as English below).
        match lang {
            NativeLanguage::Russian => &self.description_ru,
            NativeLanguage::English => self.en_or_ru(),
            NativeLanguage::Korean => self.pick(&self.description_ko),
            NativeLanguage::Vietnamese => self.pick(&self.description_vi),
        }
    }

    fn pick<'a>(&'a self, primary: &'a [String]) -> &'a [String] {
        if primary.is_empty() {
            self.en_or_ru()
        } else {
            primary
        }
    }

    fn en_or_ru(&self) -> &[String] {
        if self.description_en.is_empty() {
            &self.description_ru
        } else {
            &self.description_en
        }
    }

    pub fn popular_words(&self) -> &[String] {
        &self.popular_words
    }

    pub fn on_readings(&self) -> &[String] {
        &self.on_readings
    }

    pub fn kun_readings(&self) -> &[String] {
        &self.kun_readings
    }

    /// Per-reading corpus frequency map. Empty for legacy kanji.json without
    /// the `reading_frequencies` field.
    pub fn reading_frequencies(&self) -> &HashMap<String, u32> {
        &self.reading_frequencies
    }

    /// Corpus frequency for a specific reading, if frequency data is present.
    /// Returns `None` when the frequency map is empty (legacy data) so callers
    /// can distinguish "no data" from "frequency is zero".
    pub fn reading_frequency(&self, reading: &str) -> Option<u32> {
        if self.reading_frequencies.is_empty() {
            return None;
        }
        Some(self.reading_frequencies.get(reading).copied().unwrap_or(0))
    }

    /// Whether a reading should be treated as rare (filtered from quizzes and
    /// de-emphasised in the UI).
    ///
    /// Returns `false` when frequency data is missing entirely (legacy data)
    /// or when the reading is absent from a non-empty map (logged as a likely
    /// pipeline inconsistency). Only returns `true` when the map is non-empty,
    /// the reading is present, and its frequency is at or below
    /// [`RARE_READING_MAX_FREQ`].
    pub fn is_rare_reading(&self, reading: &str) -> bool {
        match self.reading_frequencies.get(reading) {
            Some(freq) => *freq <= RARE_READING_MAX_FREQ,
            None => {
                if !self.reading_frequencies.is_empty() {
                    // A non-empty map without an entry for a reading is a
                    // pipeline inconsistency (enrich_kanji_reading_frequencies
                    // guarantees full coverage). Surface it at `warn` so it
                    // stays visible in production builds.
                    tracing::warn!(
                        kanji = %self.kanji,
                        reading = %reading,
                        "reading missing from frequency map (pipeline inconsistency?)"
                    );
                }
                false
            },
        }
    }

    pub fn popular_words_with_translations(
        &self,
        native_language: &NativeLanguage,
    ) -> Vec<PopularWord> {
        let fallback = match native_language {
            NativeLanguage::Russian => "Перевод не найден",
            NativeLanguage::English => "Translation not found",
            NativeLanguage::Korean => "번역을 찾을 수 없습니다",
            NativeLanguage::Vietnamese => "Không tìm thấy bản dịch",
        };

        self.popular_words
            .iter()
            .map(|word| {
                let translation =
                    crate::dictionary::vocabulary::get_translation(word, native_language)
                        .unwrap_or_else(|| fallback.to_string());
                PopularWord::new(word.clone(), translation)
            })
            .collect()
    }
}

impl KanjiDatabase {
    fn from_json(json: &str) -> Result<Self, OrigaError> {
        let kanji_db: KanjiDatabaseStoredType =
            serde_json::from_str(json).map_err(|e| OrigaError::KradfileError {
                reason: format!("Failed to parse kanji.json: {}", e),
            })?;

        let kanji_map = kanji_db
            .kanji
            .into_iter()
            .filter_map(|k| {
                // A kanji key is a single character by definition; an empty
                // or multi-character key means corrupt CDN data. Skip the
                // entry (with a warning) instead of panicking or truncating.
                let mut chars = k.kanji.chars();
                let kanji_char = match (chars.next(), chars.next()) {
                    (Some(c), None) => c,
                    _ => {
                        tracing::warn!(
                            kanji = %k.kanji,
                            "kanji key is not a single character — entry skipped"
                        );
                        return None;
                    },
                };
                let jlpt = JapaneseLevel::from_str_or_default(&k.jlpt);
                Some((
                    kanji_char.to_string(),
                    KanjiInfo {
                        kanji: kanji_char,
                        jlpt,
                        step: k.step,
                        used_in: k.used_in,
                        description_ru: k.description_ru,
                        description_en: k.description_en,
                        description_ko: k.description_ko,
                        description_vi: k.description_vi,
                        popular_words: k.popular_words,
                        on_readings: k.on_readings,
                        kun_readings: k.kun_readings,
                        reading_frequencies: k.reading_frequencies,
                    },
                ))
            })
            .collect::<HashMap<String, KanjiInfo>>();

        Ok(Self { kanji_map })
    }

    pub fn get_kanji_info(&self, kanji: &str) -> Result<&KanjiInfo, OrigaError> {
        let info = self.kanji_map.get(kanji);
        if info.is_none() {
            debug!(kanji = %kanji, "Kanji not found in dictionary");
        }
        info.ok_or(OrigaError::KradfileError {
            reason: format!("Kanji {} not found in kanji database", kanji),
        })
    }

    pub fn get_kanji_list(&self, level: &JapaneseLevel) -> Vec<&KanjiInfo> {
        self.kanji_map
            .values()
            .filter(|x| x.jlpt() == level)
            .collect()
    }

    pub fn all_kanji_info(&self) -> impl Iterator<Item = &KanjiInfo> {
        self.kanji_map.values()
    }

    /// Кандзи ступени Origa (uwuwu#3164) из размеченного корпуса.
    pub fn get_kanji_by_step(&self, step: Step) -> Vec<&KanjiInfo> {
        self.kanji_map
            .values()
            .filter(|info| info.step() == Some(step))
            .collect()
    }

    pub fn all_kanji(&self) -> Vec<char> {
        self.kanji_map.values().map(|info| info.kanji).collect()
    }
}

#[derive(Serialize, Deserialize)]
struct KanjiStoredType {
    kanji: String,
    jlpt: String,
    #[serde(default)]
    step: Option<Step>,
    used_in: u32,
    #[serde(default, deserialize_with = "deserialize_string_or_vec")]
    description_ru: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_or_vec")]
    description_en: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_or_vec")]
    description_ko: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_or_vec")]
    description_vi: Vec<String>,
    popular_words: Vec<String>,
    #[serde(default)]
    on_readings: Vec<String>,
    #[serde(default)]
    kun_readings: Vec<String>,
    #[serde(default)]
    reading_frequencies: HashMap<String, u32>,
}

#[derive(Serialize, Deserialize)]
struct KanjiDatabaseStoredType {
    kanji: Vec<KanjiStoredType>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn create_valid_kanji_json() -> String {
        r#"{
            "kanji": [
                {
                    "kanji": "日",
                    "jlpt": "N5",
                    "used_in": 100,
                    "description_ru": ["день", "солнце"],
                    "description_en": ["day", "sun"],
                    "radicals": ["一", "口"],
                    "popular_words": ["日本", "日曜日"],
                    "on_readings": ["NICHI", "JITSU"],
                    "kun_readings": ["ひ", "-び"]
                },
                {
                    "kanji": "本",
                    "jlpt": "N5",
                    "used_in": 80,
                    "description_ru": ["книга", "основа"],
                    "description_en": ["book", "origin"],
                    "radicals": ["木", "一"],
                    "popular_words": ["本", "日本"],
                    "on_readings": ["HON"],
                    "kun_readings": ["もと"]
                }
            ]
        }"#
        .to_string()
    }

    fn create_invalid_json() -> String {
        "{ invalid json }".to_string()
    }

    /// True when the real corpus kanji.json is available; real-content tests
    /// early-return without it (the probe emits the skip marker).
    fn real_kanji_corpus_available() -> bool {
        !crate::corpus::corpus_absent(
            &crate::corpus::cdn_dir().join("dictionary/kanji.json"),
            "kanji dictionary",
        )
    }

    fn load_real_kanji_json() -> String {
        let kanji_path = crate::corpus::cdn_dir().join("dictionary/kanji.json");

        if kanji_path.exists() {
            std::fs::read_to_string(&kanji_path).expect("Failed to read kanji.json")
        } else {
            create_valid_kanji_json()
        }
    }

    fn ensure_test_dictionary_loaded() {
        if !is_kanji_loaded() {
            let kanji_path = crate::corpus::cdn_dir().join("dictionary/kanji.json");

            if kanji_path.exists() {
                let kanji_json =
                    std::fs::read_to_string(&kanji_path).expect("Failed to read kanji.json");
                let data = KanjiData { kanji_json };
                init_kanji(data).expect("Failed to initialize kanji dictionary");
            } else {
                let data = KanjiData {
                    kanji_json: create_valid_kanji_json(),
                };
                init_kanji(data).expect("Failed to initialize test dictionary");
            }
        }
    }

    #[test]
    fn init_kanji_valid_json_success() {
        ensure_test_dictionary_loaded();
        assert!(is_kanji_loaded());
    }

    #[test]
    fn init_kanji_invalid_json_error() {
        let result = KanjiDatabase::from_json(&create_invalid_json());
        assert!(result.is_err());
        assert!(matches!(result, Err(OrigaError::KradfileError { .. })));
    }

    #[rstest]
    #[case("日", '日', JapaneseLevel::N5)]
    #[case("人", '人', JapaneseLevel::N5)]
    #[case("本", '本', JapaneseLevel::N5)]
    fn get_kanji_info_found(
        #[case] kanji_str: &str,
        #[case] expected_char: char,
        #[case] expected_level: JapaneseLevel,
    ) {
        if !real_kanji_corpus_available() {
            return;
        }

        ensure_test_dictionary_loaded();
        let result = get_kanji_info(kanji_str);
        assert!(result.is_ok());
        let info = result.unwrap();
        assert_eq!(info.kanji(), expected_char);
        assert_eq!(info.jlpt(), &expected_level);
    }

    #[test]
    fn get_kanji_info_not_found_error() {
        ensure_test_dictionary_loaded();
        let result = get_kanji_info("𠮷");
        assert!(result.is_err());
        assert!(matches!(result, Err(OrigaError::KradfileError { .. })));
    }

    #[rstest]
    #[case(JapaneseLevel::N5)]
    #[case(JapaneseLevel::N4)]
    #[case(JapaneseLevel::N3)]
    #[case(JapaneseLevel::N2)]
    #[case(JapaneseLevel::N1)]
    fn get_kanji_list_all_levels(#[case] level: JapaneseLevel) {
        if !real_kanji_corpus_available() {
            return;
        }

        ensure_test_dictionary_loaded();
        let result = get_kanji_list(&level);
        assert!(!result.is_empty(), "Level {:?} should have kanji", level);
    }

    #[test]
    fn kanji_info_accessors() {
        ensure_test_dictionary_loaded();
        let info = get_kanji_info("日").unwrap();

        assert_eq!(info.kanji(), '日');
        assert_eq!(info.jlpt(), &JapaneseLevel::N5);
    }

    #[test]
    fn popular_word_new() {
        let word = PopularWord::new("日本".to_string(), "Japan".to_string());
        assert_eq!(word.word(), "日本");
        assert_eq!(word.translation(), "Japan");
    }

    #[test]
    fn popular_words_with_translations() {
        ensure_test_dictionary_loaded();
        let info = get_kanji_info("日").unwrap();
        let words = info.popular_words_with_translations(&NativeLanguage::Russian);
        assert!(!words.is_empty());
        assert!(!words.is_empty(), "Should have at least 1 popular word");
    }

    #[test]
    fn integration_real_dictionary() {
        if !real_kanji_corpus_available() {
            return;
        }

        ensure_test_dictionary_loaded();
        let n5_list = get_kanji_list(&JapaneseLevel::N5);
        assert!(!n5_list.is_empty());

        for kanji_str in ["日", "人", "一", "大", "年"] {
            let result = get_kanji_info(kanji_str);
            assert!(result.is_ok(), "Should find kanji: {}", kanji_str);
            let info = result.unwrap();
            assert!(!info.description(&NativeLanguage::Russian).is_empty());
            assert!(!info.popular_words().is_empty());
        }
    }

    #[test]
    fn kanji_database_from_json_with_empty_kanji_array() {
        let json = r#"{"kanji": []}"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        assert!(db.get_kanji_list(&JapaneseLevel::N5).is_empty());
    }

    #[test]
    fn kanji_database_from_json_missing_optional_fields() {
        let json = r#"{
            "kanji": [{
                "kanji": "測",
                "jlpt": "N2",
                "used_in": 100,
                "description_ru": ["измерение"],
                "description_en": ["measurement"],
                "radicals": [],
                "popular_words": []
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        let info = db.get_kanji_info("測").unwrap();
        assert!(info.popular_words().is_empty());
    }

    #[test]
    fn kanji_database_from_json_multi_char_kanji_skips_entry() {
        let json = r#"{
            "kanji": [{
                "kanji": "一二三四五六七八九十",
                "jlpt": "N5",
                "used_in": 100,
                "description_ru": ["числа"],
                "description_en": ["numbers"],
                "radicals": [],
                "popular_words": [],
                "on_readings": [],
                "kun_readings": []
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        // A multi-character kanji key is corrupt CDN data — the entry is
        // skipped (warned) rather than truncated to its first character.
        assert!(db.get_kanji_info("一").is_err());
        assert!(db.all_kanji().is_empty());
    }

    #[test]
    fn kanji_database_from_json_empty_kanji_skips_entry() {
        let json = r#"{
            "kanji": [{
                "kanji": "",
                "jlpt": "N5",
                "used_in": 100,
                "description_ru": [],
                "description_en": [],
                "radicals": [],
                "popular_words": [],
                "on_readings": [],
                "kun_readings": []
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        assert!(db.all_kanji().is_empty());
    }

    #[test]
    fn get_kanji_info_empty_string() {
        let json = load_real_kanji_json();
        let db = KanjiDatabase::from_json(&json).unwrap();
        let result = db.get_kanji_info("");
        assert!(result.is_err());
    }

    #[test]
    fn kanji_info_loads_without_the_legacy_radicals_field() {
        // The CDN file keeps `radicals` until every released client ignores
        // it (uwuwu #3481): the field is read by none and blocks nothing.
        let json = r#"{
            "kanji": [{
                "kanji": "木", "jlpt": "N5", "used_in": 100,
                "description_ru": ["дерево"], "description_en": ["tree"],
                "popular_words": []
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();

        assert_eq!(db.get_kanji_info("木").unwrap().kanji(), '木');
    }

    #[test]
    fn kanji_info_description_is_russian() {
        let json = load_real_kanji_json();
        let db = KanjiDatabase::from_json(&json).unwrap();
        let info = db.get_kanji_info("日").unwrap();
        assert!(!info.description(&NativeLanguage::Russian).is_empty());
    }

    #[test]
    fn popular_words_with_translations_fallback() {
        let json = load_real_kanji_json();
        let db = KanjiDatabase::from_json(&json).unwrap();
        let info = db.get_kanji_info("日").unwrap();
        let words = info.popular_words_with_translations(&NativeLanguage::English);
        assert!(!words.is_empty());
    }

    #[rstest]
    #[case("人", 2000)]
    #[case("一", 0)]
    #[case("日", 1000)]
    fn kanji_used_in_frequency(#[case] kanji: &str, #[case] min_used_in: u32) {
        if !real_kanji_corpus_available() {
            return;
        }

        let json = load_real_kanji_json();
        let db = KanjiDatabase::from_json(&json).unwrap();
        let info = db.get_kanji_info(kanji).unwrap();
        assert!(
            info.used_in() >= min_used_in,
            "Kanji {} should have high usage frequency",
            kanji
        );
    }

    #[test]
    fn kanji_database_clone() {
        let json = load_real_kanji_json();
        let db1 = KanjiDatabase::from_json(&json).unwrap();
        let db2 = db1.clone();
        let info1 = db1.get_kanji_info("日").unwrap();
        let info2 = db2.get_kanji_info("日").unwrap();
        assert_eq!(info1.kanji(), info2.kanji());
    }

    #[test]
    fn kanji_database_from_json_parsing_errors() {
        let invalid_json_variants = vec![
            "not json at all",
            r#"{"kanji": invalid}"#,
            r#"{"kanji": [{ "kanji": 123 }]}"#,
            "",
        ];

        for json in invalid_json_variants {
            let result = KanjiDatabase::from_json(json);
            assert!(result.is_err(), "Should fail to parse: {:?}", json);
        }
    }

    #[test]
    fn get_kanji_info_debug_logging() {
        let json = r#"{"kanji": []}"#;
        let db = KanjiDatabase::from_json(json).unwrap();

        let result = db.get_kanji_info("不存在");
        assert!(result.is_err());
    }

    #[test]
    fn get_kanji_list_filters_by_level() {
        let json = load_real_kanji_json();
        let db = KanjiDatabase::from_json(&json).unwrap();

        let n5_count = db.get_kanji_list(&JapaneseLevel::N5).len();
        let n1_count = db.get_kanji_list(&JapaneseLevel::N1).len();

        assert!(n5_count > 0, "N5 list should not be empty");
        assert_ne!(n5_count, n1_count, "N5 and N1 should have different counts");
    }

    #[test]
    fn kanji_info_all_readings_accessors() {
        let json = r#"{
            "kanji": [{
                "kanji": "会",
                "jlpt": "N4",
                "used_in": 500,
                "description_ru": ["встреча"],
                "description_en": ["meeting"],
                "radicals": ["人", "云"],
                "popular_words": ["会社"],
                "on_readings": ["カイ", "エ"],
                "kun_readings": ["あ.う"]
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        let info = db.get_kanji_info("会").unwrap();

        assert!(!info.on_readings().is_empty());
        assert!(!info.kun_readings().is_empty());

        assert!(info.on_readings().iter().any(|r| r == "カイ"));
        assert!(info.kun_readings().iter().any(|r| r == "あ.う"));
    }

    #[test]
    fn module_public_functions_isolation() {
        let json = load_real_kanji_json();
        let data = KanjiData { kanji_json: json };

        let result = init_kanji(data);
        assert!(result.is_ok());

        assert!(is_kanji_loaded());
    }

    #[test]
    fn module_get_kanji_info_public_function() {
        let json = load_real_kanji_json();
        let data = KanjiData { kanji_json: json };
        let _ = init_kanji(data);

        let result = get_kanji_info("日");
        assert!(result.is_ok());
        assert_eq!(result.unwrap().kanji(), '日');
    }

    #[test]
    fn module_get_kanji_list_public_function() {
        let json = load_real_kanji_json();
        let data = KanjiData { kanji_json: json };
        let _ = init_kanji(data);

        let result = get_kanji_list(&JapaneseLevel::N5);
        assert!(!result.is_empty());
    }

    #[test]
    fn get_kanji_info_exact_match_required() {
        let json = r#"{
            "kanji": [{
                "kanji": "日",
                "jlpt": "N5",
                "used_in": 100,
                "description_ru": ["день"],
                "description_en": ["day"],
                "radicals": ["日"],
                "popular_words": [],
                "on_readings": ["ニチ"],
                "kun_readings": ["ひ"]
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();

        let single_char = db.get_kanji_info("日");
        assert!(single_char.is_ok());

        let multi_char = db.get_kanji_info("日本");
        assert!(multi_char.is_err());
    }

    #[test]
    fn popular_word_clone() {
        let word = PopularWord::new("test".to_string(), "тест".to_string());
        let cloned = word.clone();
        assert_eq!(word.word(), cloned.word());
        assert_eq!(word.translation(), cloned.translation());
    }

    #[test]
    fn backward_compat_string_description_deserializes_to_vec() {
        let json = r#"{
            "kanji": [{
                "kanji": "日",
                "jlpt": "N5",
                "used_in": 100,
                "description_ru": "день",
                "description_en": "day",
                "radicals": ["日"],
                "popular_words": [],
                "on_readings": ["ニチ"],
                "kun_readings": ["ひ"]
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        let info = db.get_kanji_info("日").unwrap();
        assert_eq!(
            info.description(&NativeLanguage::Russian),
            "день".to_string()
        );
        assert_eq!(
            info.description(&NativeLanguage::English),
            "day".to_string()
        );
        assert_eq!(
            info.descriptions(&NativeLanguage::Russian),
            &["день".to_string()]
        );
    }

    #[test]
    fn description_joins_multiple_values() {
        let json = r#"{
            "kanji": [{
                "kanji": "可",
                "jlpt": "N4",
                "used_in": 100,
                "description_ru": ["хороший", "возможный"],
                "description_en": ["good", "possible"],
                "radicals": [],
                "popular_words": [],
                "on_readings": [],
                "kun_readings": []
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        let info = db.get_kanji_info("可").unwrap();
        assert_eq!(
            info.description(&NativeLanguage::Russian),
            "хороший, возможный"
        );
        assert_eq!(info.description(&NativeLanguage::English), "good, possible");
        assert_eq!(info.descriptions(&NativeLanguage::Russian).len(), 2);
    }

    /// Test helper: build a `KanjiInfo` with only the fields the comparator reads.
    fn make_kanji(kanji: char, used_in: u32) -> KanjiInfo {
        KanjiInfo {
            kanji,
            jlpt: JapaneseLevel::N5,
            step: None,
            used_in,
            description_ru: vec!["test".to_string()],
            description_en: vec!["test".to_string()],
            description_ko: vec![],
            description_vi: vec![],
            popular_words: vec![],
            on_readings: vec![],
            kun_readings: vec![],
            reading_frequencies: HashMap::new(),
        }
    }

    #[test]
    fn difficulty_cmp_fewer_tiles_first() {
        let one_tile = make_kanji('一', 100);
        let three_tiles = make_kanji('年', 100);

        assert_eq!(
            difficulty_cmp(&one_tile, &three_tiles, 1, 3),
            std::cmp::Ordering::Less
        );
    }

    #[test]
    fn difficulty_cmp_same_tiles_higher_used_in_first() {
        let rare = make_kanji('甲', 10);
        let frequent = make_kanji('乙', 1000);

        assert_eq!(
            difficulty_cmp(&frequent, &rare, 2, 2),
            std::cmp::Ordering::Less
        );
    }

    #[test]
    fn difficulty_cmp_same_tiles_same_used_in_equal() {
        let a = make_kanji('甲', 500);
        let b = make_kanji('乙', 500);

        assert_eq!(difficulty_cmp(&a, &b, 2, 2), std::cmp::Ordering::Equal);
    }

    #[test]
    fn difficulty_cmp_tiles_take_priority_over_used_in() {
        let few = make_kanji('一', 10);
        let many = make_kanji('森', 9999);

        assert_eq!(difficulty_cmp(&few, &many, 2, 3), std::cmp::Ordering::Less);
    }

    /// Test helper: a `KanjiInfo` with explicit reading_frequencies for
    /// rarity tests. Two readings, one frequent, one rare at the threshold.
    fn make_kanji_with_freq() -> KanjiInfo {
        let mut freqs = HashMap::new();
        freqs.insert("セイ".to_string(), 1414);
        freqs.insert("なる".to_string(), RARE_READING_MAX_FREQ);
        KanjiInfo {
            kanji: '生',
            jlpt: JapaneseLevel::N5,
            step: None,
            used_in: 1526,
            description_ru: vec!["жизнь".to_string()],
            description_en: vec!["life".to_string()],
            description_ko: vec![],
            description_vi: vec![],
            popular_words: vec![],
            on_readings: vec!["セイ".to_string()],
            kun_readings: vec!["なる".to_string()],
            reading_frequencies: freqs,
        }
    }

    #[test]
    fn reading_frequency_returns_corpus_count_for_known_reading() {
        let info = make_kanji_with_freq();
        assert_eq!(info.reading_frequency("セイ"), Some(1414));
    }

    #[test]
    fn reading_frequency_returns_zero_for_missing_key_in_nonempty_map() {
        // A non-empty map without an entry for a reading indicates a pipeline
        // inconsistency. The accessor surfaces it as Some(0) so callers can
        // distinguish from the "no data at all" case (None).
        let info = make_kanji_with_freq();
        assert_eq!(info.reading_frequency("not-in-map"), Some(0));
    }

    #[test]
    fn reading_frequency_returns_none_for_empty_map() {
        let info = make_kanji('日', 100);
        assert_eq!(info.reading_frequency("ニチ"), None);
    }

    #[test]
    fn is_rare_reading_true_at_threshold() {
        // freq == RARE_READING_MAX_FREQ is rare (inclusive).
        let info = make_kanji_with_freq();
        assert!(info.is_rare_reading("なる"));
    }

    #[test]
    fn is_rare_reading_false_above_threshold() {
        let info = make_kanji_with_freq();
        assert!(!info.is_rare_reading("セイ"));
    }

    #[test]
    fn is_rare_reading_returns_false_for_empty_map() {
        // Legacy kanji.json (no reading_frequencies field) → nothing is rare.
        let info = make_kanji('日', 100);
        assert!(!info.is_rare_reading("ニチ"));
    }

    #[test]
    fn is_rare_reading_returns_false_for_missing_key_in_nonempty_map() {
        // A non-empty map missing a reading is a pipeline bug; we must NOT
        // silently treat the reading as rare (would hide it from the user).
        let info = make_kanji_with_freq();
        assert!(!info.is_rare_reading("unknown-reading"));
    }

    #[test]
    fn reading_frequencies_defaults_to_empty_for_legacy_json() {
        // Back-compat: a kanji.json entry without the reading_frequencies
        // field must still parse, with an empty map.
        let json = r#"{
            "kanji": [{
                "kanji": "日",
                "jlpt": "N5",
                "used_in": 100,
                "description_ru": ["день"],
                "description_en": ["day"],
                "radicals": ["日"],
                "popular_words": [],
                "on_readings": ["ニチ"],
                "kun_readings": ["ひ"]
            }]
        }"#;
        let db = KanjiDatabase::from_json(json).unwrap();
        let info = db.get_kanji_info("日").unwrap();
        assert!(info.reading_frequencies().is_empty());
        assert!(!info.is_rare_reading("ニチ"));
    }

    #[test]
    fn reading_frequencies_loaded_from_real_kanji_json() {
        if !real_kanji_corpus_available() {
            return;
        }

        // Smoke: the real kanji.json (enriched by the pipeline) exposes
        // non-empty frequencies for 生, with the spotlight anchors we rely on
        // in the pipeline --validate step.
        //
        // Back-compat: this test early-returns when the kanji.json on disk
        // (or CDN) lacks `reading_frequencies` (e.g. before the enriched
        // version is deployed). The feature degrades gracefully — without
        // frequencies, no reading is rare, so quizzes and UI behave as
        // before. Once the enriched kanji.json is deployed, this test
        // automatically exercises the spotlight anchors.
        let json = load_real_kanji_json();
        let db = KanjiDatabase::from_json(&json).unwrap();
        let info = db.get_kanji_info("生").unwrap();
        if info.reading_frequencies().is_empty() {
            eprintln!(
                "Skipping: kanji.json without reading_frequencies. \
                 Run `python scripts/enrich_kanji_reading_frequencies.py --apply` \
                 (or wait for the CDN deploy) to enable this test."
            );
            return;
        }
        assert_eq!(info.reading_frequency("セイ"), Some(1414));
        assert!(!info.is_rare_reading("セイ"));
        assert!(!info.is_rare_reading("なる")); // f=17, above threshold
    }
}

#[cfg(test)]
mod tests_ko_vi_fallback {
    use super::*;

    fn fixture_database() -> KanjiDatabase {
        let kanji_json = r#"{
            "kanji": [
                {
                    "kanji": "日",
                    "jlpt": "N5",
                    "used_in": 100,
                    "description_ru": ["день", "солнце"],
                    "description_en": ["day", "sun"],
                    "radicals": ["一", "口"],
                    "popular_words": ["日本"],
                    "on_readings": ["NICHI"],
                    "kun_readings": ["ひ"]
                }
            ]
        }"#;

        KanjiDatabase::from_json(kanji_json).expect("fixture must parse")
    }

    #[test]
    fn korean_description_falls_back_to_english() {
        // Legacy CDN data (no `_ko`/`_vi` fields): KO/VI degrade to the
        // English projection, never panic and never leak Russian.
        let json = r#"{
            "kanji": [
                {
                    "kanji": "日",
                    "jlpt": "N5",
                    "used_in": 100,
                    "description_ru": ["день", "солнце"],
                    "description_en": ["day", "sun"],
                    "radicals": ["日"],
                    "popular_words": ["日本"]
                }
            ]
        }"#;
        let db = KanjiDatabase::from_json(json).expect("fixture must parse");
        let info = db.get_kanji_info("日").expect("fixture kanji");
        assert_eq!(
            info.description(&NativeLanguage::Korean),
            info.description(&NativeLanguage::English)
        );
        assert_eq!(
            info.description(&NativeLanguage::Vietnamese),
            info.description(&NativeLanguage::English)
        );
    }

    #[test]
    fn korean_vietnamese_descriptions_use_merged_fields() {
        let json = r#"{
            "kanji": [
                {
                    "kanji": "日",
                    "jlpt": "N5",
                    "used_in": 100,
                    "description_ru": ["день"],
                    "description_en": ["day"],
                    "description_ko": ["날"],
                    "description_vi": ["ngày"],
                    "radicals": ["日"],
                    "popular_words": ["日本"]
                }
            ]
        }"#;
        let db = KanjiDatabase::from_json(json).expect("fixture must parse");
        let info = db.get_kanji_info("日").expect("fixture kanji");
        assert_eq!(info.description(&NativeLanguage::Korean), "날");
        assert_eq!(info.description(&NativeLanguage::Vietnamese), "ngày");
        assert_eq!(info.description(&NativeLanguage::English), "day");
        assert_eq!(info.description(&NativeLanguage::Russian), "день");
    }

    #[test]
    fn korean_popular_words_fallback_is_english() {
        let db = fixture_database();
        let info = db.get_kanji_info("日").expect("fixture kanji");
        let fallbacks = info.popular_words_with_translations(&NativeLanguage::Korean);
        assert!(!fallbacks.is_empty());
        assert!(
            !fallbacks
                .iter()
                .any(|w| w.translation() == "Перевод не найден"),
            "KO fallback must not leak the Russian string"
        );
    }
}

#[cfg(test)]
mod step_tests {
    use super::*;

    fn entry(step_field: &str) -> String {
        format!(
            r#"{{"kanji":[{{"kanji":"本","jlpt":"N5",{step_field}"used_in":10,
                "description_ru":["книга"],"description_en":["book"],
                "popular_words":["本"],"on_readings":["ホン"],"kun_readings":["もと"]}}]}}"#
        )
    }

    #[test]
    fn kanji_step_reads_the_marked_corpus_field() {
        let db = KanjiDatabase::from_json(&entry(r#""step":"A1-2","#)).expect("marked json");
        assert_eq!(
            db.get_kanji_info("本").expect("entry").step(),
            Some(Step::A1_2)
        );
        // JLPT stays readable next to the step.
        assert_eq!(
            db.get_kanji_info("本").expect("entry").jlpt(),
            &JapaneseLevel::N5
        );
    }

    #[test]
    fn kanji_step_is_none_for_a_corpus_without_marking() {
        let db = KanjiDatabase::from_json(&entry("")).expect("unmarked json");
        assert_eq!(db.get_kanji_info("本").expect("entry").step(), None);
    }

    /// Released clients deserialize `kanji.json` with the previous struct:
    /// it has no `step` field and serde ignores unknown fields, so the
    /// marked file opens in the old app (LV-3164-9).
    #[test]
    fn previous_kanji_shape_reads_the_marked_file() {
        #[derive(Deserialize)]
        struct PreviousEntry {
            jlpt: String,
            used_in: u32,
        }
        #[derive(Deserialize)]
        struct PreviousFile {
            kanji: Vec<PreviousEntry>,
        }
        let file: PreviousFile = serde_json::from_str(&entry(r#""step":"A1-2","#))
            .expect("released shape reads the marked file");
        assert_eq!(file.kanji[0].jlpt, "N5");
        assert_eq!(file.kanji[0].used_in, 10);
    }

    #[test]
    fn kanji_step_rejects_an_unknown_step_name() {
        assert!(KanjiDatabase::from_json(&entry(r#""step":"N5","#)).is_err());
    }
}
