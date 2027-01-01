//! Kanji components dictionary: `dictionary/kanji_components.json`, built
//! by `scripts/build_kanji_components.py` from KanjiVG r20250816 (CC BY-SA
//! 3.0). One kanji → its stroke tiles: parts of the glyph in the place and
//! size they have inside it. The element metadata (localized names) comes
//! from the same file.
//!
//! Learning rules over the tiles (neighbours, similarity) live in
//! `domain::knowledge::kanji_structure`.

use std::{collections::HashMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

use crate::domain::{NativeLanguage, OrigaError};

static COMPONENTS: OnceLock<ComponentDatabase> = OnceLock::new();

/// Side of the 109×109 canvas the strokes are drawn on (KanjiVG frame).
pub const COMPONENT_CANVAS: f32 = 109.0;

/// One tile of a kanji: a part of the glyph with its strokes verbatim from
/// KanjiVG and its frame `[x, y, w, h]` on the canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrokeTile {
    /// Element the tile stands for; `None` for an unnamed group.
    #[serde(rename = "e")]
    pub element: Option<char>,
    /// Position inside the parent (`left`, `top`, `kamae`, …); `None` when
    /// KanjiVG names none.
    #[serde(rename = "p")]
    pub position: Option<String>,
    /// Stroke paths (`d` attributes), in stroke order.
    #[serde(rename = "s")]
    pub strokes: Vec<String>,
    #[serde(rename = "b")]
    pub frame: [f32; 4],
}

impl StrokeTile {
    /// Key two tiles share when they are the same component: the element
    /// for a named tile, the strokes joined for an unnamed one.
    pub fn key(&self) -> String {
        component_key(self.element, &self.strokes)
    }

    /// Name for a text line: the element, `?` for an unnamed tile. A tile
    /// is drawn by its strokes, so an element outside the Basic Multilingual
    /// Plane (9 SIP elements of the corpus) needs no font glyph: its label
    /// degrades to `?` instead of a tofu box.
    pub fn label(&self) -> String {
        self.element
            .filter(|element| (*element as u32) <= 0xFFFF)
            .map(String::from)
            .unwrap_or_else(|| "?".to_string())
    }
}

/// Identity key of a component (see [`StrokeTile::key`]).
pub fn component_key(element: Option<char>, strokes: &[String]) -> String {
    match element {
        Some(element) => element.to_string(),
        None => format!("#{}", strokes.join(";")),
    }
}

/// Metadata of an element: the former radical record, localized. Every
/// stored field is optional: the generator omits the empty ones, and a
/// record missing a field must not reject the dictionary — it is a
/// critical resource, and a rejected load is the error screen instead of
/// the app (review round 1, Low). An absent name or description reads as
/// empty, which the card hides. `strokeCount` and `jlpt` stay in the file
/// and are read by no one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentInfo {
    #[serde(skip)]
    element: char,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    name_en: Option<String>,
    #[serde(default)]
    description_en: Option<String>,
    #[serde(default)]
    name_ko: Option<String>,
    #[serde(default)]
    description_ko: Option<String>,
    #[serde(default)]
    name_vi: Option<String>,
    #[serde(default)]
    description_vi: Option<String>,
}

impl ComponentInfo {
    /// The character the metadata belongs to.
    pub fn element(&self) -> char {
        self.element
    }

    /// Localized name. An empty string means "no translation for this
    /// language yet": callers hide the line.
    pub fn name(&self, lang: &NativeLanguage) -> &str {
        match lang {
            NativeLanguage::English => self.name_en.as_deref().unwrap_or(""),
            NativeLanguage::Korean => self
                .name_ko
                .as_deref()
                .or(self.name_en.as_deref())
                .unwrap_or(""),
            NativeLanguage::Vietnamese => self
                .name_vi
                .as_deref()
                .or(self.name_en.as_deref())
                .unwrap_or(""),
            NativeLanguage::Russian => &self.name,
        }
    }

    /// Localized description; the empty-string contract of [`Self::name`].
    pub fn description(&self, lang: &NativeLanguage) -> &str {
        match lang {
            NativeLanguage::English => self.description_en.as_deref().unwrap_or(""),
            NativeLanguage::Korean => self
                .description_ko
                .as_deref()
                .or(self.description_en.as_deref())
                .unwrap_or(""),
            NativeLanguage::Vietnamese => self
                .description_vi
                .as_deref()
                .or(self.description_en.as_deref())
                .unwrap_or(""),
            NativeLanguage::Russian => &self.description,
        }
    }
}

#[derive(Deserialize)]
struct StoredKanji {
    #[serde(default)]
    tiles: Vec<StrokeTile>,
    /// Strokes of the kanji that belong to no tile (the root's own
    /// strokes in KanjiVG); a blob built before the field has none.
    #[serde(default)]
    rest: Vec<String>,
}

#[derive(Deserialize)]
struct StoredFile {
    kanji: HashMap<String, StoredKanji>,
    #[serde(default)]
    elements: HashMap<String, ComponentInfo>,
}

/// Strokes of one kanji: its tiles and the strokes no tile holds.
#[derive(Debug, Clone, PartialEq)]
pub struct KanjiStrokes {
    tiles: Vec<StrokeTile>,
    rest: Vec<String>,
}

struct ComponentDatabase {
    kanji: HashMap<char, KanjiStrokes>,
    elements: HashMap<char, ComponentInfo>,
}

fn single_char(key: &str) -> Option<char> {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => Some(ch),
        _ => None,
    }
}

fn parse(json: &str) -> Result<ComponentDatabase, OrigaError> {
    let stored: StoredFile = serde_json::from_str(json).map_err(|e| OrigaError::KradfileError {
        reason: format!("Failed to parse kanji_components.json: {e}"),
    })?;
    let kanji = stored
        .kanji
        .into_iter()
        .filter_map(|(key, record)| {
            single_char(&key).map(|ch| {
                (
                    ch,
                    KanjiStrokes {
                        tiles: record.tiles,
                        rest: record.rest,
                    },
                )
            })
        })
        .collect();
    let elements = stored
        .elements
        .into_iter()
        .filter_map(|(key, record)| single_char(&key).map(|ch| (ch, record)))
        .map(|(ch, mut record)| {
            record.element = ch;
            (ch, record)
        })
        .collect();
    Ok(ComponentDatabase { kanji, elements })
}

pub fn init_kanji_components(json: &str) -> Result<(), OrigaError> {
    if is_kanji_components_loaded() {
        return Ok(());
    }
    COMPONENTS.set(parse(json)?).ok();
    Ok(())
}

pub fn is_kanji_components_loaded() -> bool {
    COMPONENTS.get().is_some()
}

/// Tiles of a kanji in cutting order. Empty for a kanji without tiles and
/// until the dictionary is loaded.
pub fn kanji_tiles(kanji: char) -> &'static [StrokeTile] {
    kanji_strokes(kanji).tiles.as_slice()
}

/// Strokes of a kanji that no tile holds: the tiles of every zone plus
/// these are the whole glyph. Empty until the dictionary is loaded.
pub fn kanji_rest(kanji: char) -> &'static [String] {
    kanji_strokes(kanji).rest.as_slice()
}

fn kanji_strokes(kanji: char) -> &'static KanjiStrokes {
    static EMPTY: OnceLock<KanjiStrokes> = OnceLock::new();
    COMPONENTS
        .get()
        .and_then(|db| db.kanji.get(&kanji))
        .unwrap_or_else(|| {
            EMPTY.get_or_init(|| KanjiStrokes {
                tiles: Vec::new(),
                rest: Vec::new(),
            })
        })
}

/// Metadata of an element; `Err` until the dictionary is loaded or when the
/// element carries none.
pub fn get_component_info(element: char) -> Result<&'static ComponentInfo, OrigaError> {
    COMPONENTS
        .get()
        .and_then(|db| db.elements.get(&element))
        .ok_or_else(|| OrigaError::KradfileError {
            reason: format!("No metadata for component {element}"),
        })
}

/// Metadata of every element the dictionary carries, in no given order.
/// Empty until the dictionary is loaded.
pub fn all_component_info() -> Vec<&'static ComponentInfo> {
    COMPONENTS
        .get()
        .map(|db| db.elements.values().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{
        "kanji": {
            "持": {"tiles": [
                {"e": "扌", "p": "left", "s": ["M1,1"], "b": [1.0, 1.0, 2.0, 3.0]},
                {"e": "寺", "p": "right", "s": ["M5,5", "M6,6"], "b": [5.0, 5.0, 4.0, 4.0]}
            ], "rest": ["M7,7"]},
            "門": {"tiles": [
                {"e": null, "p": "left", "s": ["M0,0"], "b": [0.0, 0.0, 1.0, 1.0]},
                {"e": null, "p": "right", "s": ["M9,9"], "b": [9.0, 9.0, 1.0, 1.0]}
            ]},
            "人": {"tiles": []}
        },
        "elements": {
            "言": {"strokeCount": 7, "jlpt": "N5", "name": "Речь", "name_en": "Speech",
                   "description": "слова", "description_en": "Words"}
        }
    }"#;

    #[test]
    fn tiles_of_a_kanji_keep_element_position_and_strokes() {
        let db = parse(JSON).unwrap();

        let tiles = &db.kanji[&'持'].tiles;
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[0].element, Some('扌'));
        assert_eq!(tiles[0].position.as_deref(), Some("left"));
        assert_eq!(
            tiles[1].strokes,
            vec!["M5,5".to_string(), "M6,6".to_string()]
        );
        assert_eq!(tiles[1].frame, [5.0, 5.0, 4.0, 4.0]);
        assert!(
            db.kanji[&'人'].tiles.is_empty(),
            "a kanji without tiles is present"
        );
        // Strokes no tile holds stay with the kanji; a record without the
        // field (an older blob) has none.
        assert_eq!(db.kanji[&'持'].rest, ["M7,7"]);
        assert!(db.kanji[&'門'].rest.is_empty());
    }

    #[test]
    fn tile_key_is_the_element_or_the_strokes_of_an_unnamed_tile() {
        let db = parse(JSON).unwrap();

        assert_eq!(db.kanji[&'持'].tiles[0].key(), "扌");
        assert_eq!(db.kanji[&'門'].tiles[0].key(), "#M0,0");
        assert_eq!(db.kanji[&'門'].tiles[1].key(), "#M9,9");
        assert_eq!(db.kanji[&'門'].tiles[0].label(), "?");
        assert_eq!(db.kanji[&'持'].tiles[1].label(), "寺");
        let sip = StrokeTile {
            element: Some('\u{200A2}'),
            position: None,
            strokes: vec!["M0,0".to_string()],
            frame: [0.0, 0.0, 1.0, 1.0],
        };
        assert_eq!(
            sip.key(),
            "\u{200A2}",
            "a SIP element keeps its key for matching"
        );
        assert_eq!(sip.label(), "?", "no shipped font draws it: no tofu");
    }

    #[test]
    fn element_metadata_is_localized_with_an_english_fallback() {
        let db = parse(JSON).unwrap();
        let info = &db.elements[&'言'];

        assert_eq!(info.element(), '言');
        assert_eq!(info.name(&NativeLanguage::Russian), "Речь");
        assert_eq!(info.description(&NativeLanguage::English), "Words");
        assert_eq!(
            info.name(&NativeLanguage::Korean),
            "Speech",
            "no KO field: English"
        );
        assert_eq!(info.description(&NativeLanguage::Vietnamese), "Words");
    }

    #[test]
    fn an_element_record_without_fields_loads_with_empty_copy() {
        // The generator omits empty metadata; the dictionary is a critical
        // resource, so one sparse record must not reject the whole file.
        let db = parse(
            r#"{"kanji": {"一": {"tiles": []}}, "elements": {"一": {}, "言": {"name": "Речь"}}}"#,
        )
        .expect("a sparse element record parses");

        let bare = &db.elements[&'一'];
        assert_eq!(bare.name(&NativeLanguage::Russian), "");
        assert_eq!(bare.description(&NativeLanguage::English), "");
        assert_eq!(db.elements[&'言'].name(&NativeLanguage::Russian), "Речь");
    }

    #[test]
    fn a_key_that_is_not_one_character_is_skipped() {
        let db = parse(r#"{"kanji": {"12": {"tiles": []}, "一": {"tiles": []}}, "elements": {}}"#)
            .unwrap();

        assert_eq!(db.kanji.len(), 1);
        assert!(db.kanji.contains_key(&'一'));
    }

    #[test]
    fn a_broken_file_is_refused() {
        let error = init_kanji_components("{");

        assert!(matches!(error, Err(OrigaError::KradfileError { .. })));
    }
}
