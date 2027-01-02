//! The validation progress JSONL: which words are still invalid,
//! and rewriting the file down to the words still in the queue.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use origa::domain::OrigaError;

#[derive(Debug, serde::Deserialize)]
struct ValidationRecord {
    word: String,
    valid: bool,
}

pub(super) fn load_invalid_words(jsonl_path: &Path) -> Result<Vec<String>, OrigaError> {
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

pub(super) fn rewrite_jsonl_without_words(
    jsonl_path: &Path,
    remaining_words: &HashSet<&str>,
) -> Result<(), OrigaError> {
    let content = fs::read_to_string(jsonl_path).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to read {}: {}", jsonl_path.display(), e),
    })?;

    let mut kept_lines = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(record) = serde_json::from_str::<ValidationRecord>(line) {
            if remaining_words.contains(record.word.as_str()) {
                kept_lines.push(line.to_string());
            }
        }
    }

    let output = kept_lines.join("\n");
    fs::write(jsonl_path, output).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to write {}: {}", jsonl_path.display(), e),
    })?;

    Ok(())
}
