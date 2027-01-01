//! Part of `import_anki_pack.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
