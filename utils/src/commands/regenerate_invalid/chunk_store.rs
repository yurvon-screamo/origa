//! The dictionary chunk files: load every chunk_*.json object,
//! patch entries in place, save the modified chunks back.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use origa::domain::OrigaError;

pub(super) struct ChunkFile {
    pub path: PathBuf,
    pub data: serde_json::Map<String, serde_json::Value>,
}

pub(super) fn load_all_chunks(vocab_path: &Path) -> Result<Vec<ChunkFile>, OrigaError> {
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

fn save_chunk(chunk: &ChunkFile) -> Result<(), OrigaError> {
    let json =
        serde_json::to_string_pretty(&chunk.data).map_err(|e| OrigaError::TokenizerError {
            reason: format!("Failed to serialize chunk {}: {}", chunk.path.display(), e),
        })?;

    fs::write(&chunk.path, json).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to write {}: {}", chunk.path.display(), e),
    })?;

    Ok(())
}

pub(super) fn save_modified_chunks(
    chunks: &[ChunkFile],
    modified_indices: &HashSet<usize>,
) -> Result<(), OrigaError> {
    for &idx in modified_indices {
        save_chunk(&chunks[idx])?;
    }
    Ok(())
}
