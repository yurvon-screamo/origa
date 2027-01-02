//! The .apkg container and its SQLite database: pull the collection
//! database out of the zip, open it in memory, read models and notes.

use std::io::{Cursor, Read};

use rusqlite::Connection;
use serde_json::Value;
use tracing::warn;
use zip::ZipArchive;

use crate::domain::OrigaError;

use super::AnkiDeckInfo;
use super::field_detection::detect_fields;

const ANKI_DB_FILES: &[&str] = &[
    "collection.anki21b",
    "collection.anki21",
    "collection.anki2",
];

pub fn extract_anki_db_bytes(data: &[u8]) -> Result<Vec<u8>, OrigaError> {
    let cursor = Cursor::new(data);
    let mut archive = ZipArchive::new(cursor).map_err(|e| OrigaError::AnkiInvalidFile {
        reason: format!("Failed to read ZIP archive: {}", e),
    })?;
    for &db_file in ANKI_DB_FILES {
        if let Ok(mut entry) = archive.by_name(db_file) {
            let mut bytes = Vec::new();
            Read::read_to_end(&mut entry, &mut bytes).map_err(|e| OrigaError::AnkiInvalidFile {
                reason: format!("Failed to read '{}': {}", db_file, e),
            })?;
            if !bytes.is_empty() {
                return Ok(bytes);
            }
        }
    }
    Err(OrigaError::AnkiDatabaseNotFound {
        filename: "collection.anki21/anki21b/anki2".to_string(),
    })
}

pub fn read_anki_database(db_bytes: &[u8]) -> Result<AnkiDeckInfo, OrigaError> {
    let conn = open_db(db_bytes)?;
    let models_json = query_models(&conn)?;
    let models: Value =
        serde_json::from_str(&models_json).map_err(|e| OrigaError::AnkiInvalidFile {
            reason: format!("Failed to parse models JSON: {}", e),
        })?;
    let detected_fields = detect_fields(&models)?;
    Ok(AnkiDeckInfo { detected_fields })
}

pub(super) fn open_db(db_bytes: &[u8]) -> Result<Connection, OrigaError> {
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

pub(super) fn query_models(conn: &Connection) -> Result<String, OrigaError> {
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

pub(super) fn query_notes(conn: &Connection) -> Result<Vec<String>, OrigaError> {
    let mut stmt =
        conn.prepare("SELECT flds FROM notes")
            .map_err(|e| OrigaError::AnkiInvalidFile {
                reason: format!("Failed to query notes: {}", e),
            })?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| OrigaError::AnkiInvalidFile {
            reason: format!("Failed to read notes: {}", e),
        })?;
    let mut fields = Vec::new();
    for row in rows {
        match row {
            Ok(flds) => fields.push(flds),
            Err(e) => warn!("Failed to read note field: {}", e),
        }
    }
    Ok(fields)
}
