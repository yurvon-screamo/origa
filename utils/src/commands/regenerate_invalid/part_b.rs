//! Part of `regenerate_invalid.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn rewrite_jsonl_without_words(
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
pub(crate) fn load_all_chunks(vocab_path: &Path) -> Result<Vec<ChunkFile>, OrigaError> {
    let mut chunks = Vec::new();

    for entry in fs::read_dir(vocab_path).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to read directory {}: {}", vocab_path.display(), e),
    })? {
        let entry = entry.map_err(|e| OrigaError::TokenizerError {
            reason: format!("Failed to read entry: {}", e),
        })?;
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !file_name.starts_with("chunk_") || !file_name.ends_with(".json") {
            continue;
        }

        let content = fs::read_to_string(&path).map_err(|e| OrigaError::TokenizerError {
            reason: format!("Failed to read {}: {}", path.display(), e),
        })?;

        let json: serde_json::Value =
            serde_json::from_str(&content).map_err(|e| OrigaError::TokenizerError {
                reason: format!("Failed to parse {}: {}", path.display(), e),
            })?;

        if let Some(obj) = json.as_object() {
            chunks.push(ChunkFile {
                path,
                data: obj.clone(),
            });
        }
    }

    Ok(chunks)
}
