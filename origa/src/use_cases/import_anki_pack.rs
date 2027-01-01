use crate::domain::{Card, OrigaError, VocabularyCard};
use crate::traits::UserRepository;
use crate::use_cases::anki_identity::collapse_pending_cards;
use rusqlite::Connection;
use serde_json::Value;
use std::io::{Cursor, Read};
use tracing::{debug, info, warn};
use zip::ZipArchive;
#[allow(unused_imports, wildcard_imports)]
use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


const ANKI_DB_FILES: &[&str] = &[
    "collection.anki21b",
    "collection.anki21",
    "collection.anki2",
];
const FIELD_SEP: char = '\x1f';

#[derive(Debug, Clone)]
pub struct AnkiCard {
    pub word: String,
    pub translation: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AnkiFieldInfo {
    pub name: String,
    pub index: usize,
}

#[derive(Debug, Clone)]
pub struct AnkiDeckInfo {
    pub detected_fields: Vec<AnkiFieldInfo>,
}

pub struct ImportAnkiPackResult {
    pub total_created_count: usize,
    pub skipped_words: Vec<String>,
}



pub fn parse_cards(
    models: &Value,
    notes_fields: &[String],
    word_tag: &str,
    translation_tag: Option<&str>,
) -> Result<Vec<AnkiCard>, OrigaError> {
    let (word_idx, trans_idx) = find_field_indices(models, word_tag, translation_tag)?;
    let mut cards = Vec::new();
    for flds in notes_fields {
        let (word, translation) = parse_fields(flds, word_idx, trans_idx);
        if !word.is_empty() {
            cards.push(AnkiCard { word, translation });
        }
    }
    Ok(cards)
}


pub struct ImportAnkiPackUseCase<'a, R: UserRepository> {
    repository: &'a R,
}


fn open_db(db_bytes: &[u8]) -> Result<Connection, OrigaError> {
    let mut conn = Connection::open_in_memory().map_err(|e| OrigaError::AnkiInvalidFile {
        reason: format!("Failed to create in-memory database: {}", e),
    })?;
    let sz = db_bytes.len();
    conn.deserialize_read_exact("main", Cursor::new(db_bytes), sz, true)
        .map_err(|e| OrigaError::AnkiInvalidFile {
            reason: format!("Failed to load database from bytes: {}", e),
        })?;
    Ok(conn)
}

fn query_models(conn: &Connection) -> Result<String, OrigaError> {
    let mut stmt =
        conn.prepare("SELECT models FROM col")
            .map_err(|e| OrigaError::AnkiInvalidFile {
                reason: format!("Failed to query models: {}", e),
            })?;
    stmt.query_row([], |row| row.get(0))
        .map_err(|e| OrigaError::AnkiInvalidFile {
            reason: format!("Failed to read models: {}", e),
        })
}




fn parse_fields(flds: &str, word_idx: usize, trans_idx: Option<usize>) -> (String, Option<String>) {
    let fields: Vec<&str> = flds.split(FIELD_SEP).collect();
    let word = clean_html(fields.get(word_idx).unwrap_or(&""));
    let translation = trans_idx.and_then(|idx| {
        let cleaned = clean_html(fields.get(idx).unwrap_or(&""));
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    });
    (word, translation)
}


