//! Part of `import_anki_pack.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub fn extract_cards(
    data: &[u8],
    word_tag: &str,
    translation_tag: Option<&str>,
) -> Result<(Vec<AnkiCard>, Vec<AnkiFieldInfo>), OrigaError> {
    let db_bytes = extract_anki_db_bytes(data)?;
    let conn = open_db(&db_bytes)?;
    let models_json = query_models(&conn)?;
    let notes_fields = query_notes(&conn)?;
    let models: Value =
        serde_json::from_str(&models_json).map_err(|e| OrigaError::AnkiInvalidFile {
            reason: format!("Failed to parse models JSON: {}", e),
        })?;
    let detected_fields = detect_fields(&models)?;
    let cards = parse_cards(&models, &notes_fields, word_tag, translation_tag)?;
    Ok((cards, detected_fields))
}
pub(crate) fn query_notes(conn: &Connection) -> Result<Vec<String>, OrigaError> {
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
pub(crate) fn detect_fields(models: &Value) -> Result<Vec<AnkiFieldInfo>, OrigaError> {
    let mut seen = std::collections::HashSet::new();
    let mut fields = Vec::new();
    if let Some(map) = models.as_object() {
        for (_id, data) in map {
            if let Some(flds) = data["flds"].as_array() {
                for (i, f) in flds.iter().enumerate() {
                    if let Some(name) = f["name"].as_str() {
                        if seen.insert(name.to_string()) {
                            fields.push(AnkiFieldInfo {
                                name: name.to_string(),
                                index: i,
                            });
                        }
                    }
                }
            }
        }
    }
    Ok(fields)
}
