//! The grammar corpus file: resolve its path and load/save the JSON
//! (tolerating a UTF-8 BOM on load).

use std::fs;
use std::path::PathBuf;

use origa::domain::OrigaError;
use serde_json::Value;

pub(super) fn resolve_grammar_path(custom_path: Option<&PathBuf>) -> PathBuf {
    match custom_path {
        Some(p) => p.clone(),
        None => crate::utils::cdn_dir()
            .join("grammar")
            .join("grammar_v3.json"),
    }
}

pub(super) fn load_grammar_json(path: &PathBuf) -> Result<Value, OrigaError> {
    let content = fs::read_to_string(path).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to read {}: {}", path.display(), e),
    })?;
    // Strip UTF-8 BOM if present
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(&content);
    serde_json::from_str(content).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to parse {}: {}", path.display(), e),
    })
}

pub(super) fn save_grammar_json(path: &PathBuf, data: &Value) -> Result<(), OrigaError> {
    let json = serde_json::to_string_pretty(data).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to serialize grammar JSON: {}", e),
    })?;
    fs::write(path, json).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to write {}: {}", path.display(), e),
    })
}
