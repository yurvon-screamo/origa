//! Part of `regenerate_invalid.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn load_invalid_words(jsonl_path: &Path) -> Result<Vec<String>, OrigaError> {
    if !jsonl_path.exists() {
        return Err(OrigaError::TokenizerError {
            reason: format!("Progress file not found: {}", jsonl_path.display()),
        });
    }

    let content = fs::read_to_string(jsonl_path).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to read {}: {}", jsonl_path.display(), e),
    })?;

    let mut invalid_words = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(record) = serde_json::from_str::<ValidationRecord>(line) {
            if !record.valid {
                invalid_words.push(record.word);
            }
        }
    }

    Ok(invalid_words)
}
