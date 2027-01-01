use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use origa::domain::OrigaError;
use tokio::sync::Semaphore;

use crate::api::translate_word;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


#[derive(Debug, serde::Deserialize)]
struct ValidationRecord {
    word: String,
    valid: bool,
}



struct ChunkFile {
    path: PathBuf,
    data: serde_json::Map<String, serde_json::Value>,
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

fn save_modified_chunks(
    chunks: &[ChunkFile],
    modified_indices: &HashSet<usize>,
) -> Result<(), OrigaError> {
    for &idx in modified_indices {
        save_chunk(&chunks[idx])?;
    }
    Ok(())
}

