//! One translation batch: fan out with the worker semaphore, then
//! apply the results into the chunk objects. Words whose translation
//! came back empty, that no chunk holds, or that failed stay in the
//! queue (returned as failed_words, in result order).

use std::collections::HashSet;
use std::sync::Arc;

use origa::domain::OrigaError;
use tokio::sync::Semaphore;

use crate::api::{VocabularyEntry, translate_word};

use super::chunk_store::ChunkFile;

type TranslateResult = (String, Result<VocabularyEntry, OrigaError>);

/// Outcome of applying one batch: touched chunk indices, what the
/// progress file loses (successfully_processed) and what stays queued.
pub(super) struct BatchOutcome {
    pub modified_indices: HashSet<usize>,
    pub successfully_processed: Vec<String>,
    pub failed_words: Vec<String>,
    pub updated: usize,
    pub failed: usize,
}

pub(super) async fn translate_batch(
    batch: Vec<String>,
    workers: usize,
    api_base: String,
    api_key: String,
    to_russian: bool,
    to_english: bool,
) -> Vec<TranslateResult> {
    let semaphore = Arc::new(Semaphore::new(workers));
    let mut handles = Vec::new();

    for word in batch {
        let semaphore = Arc::clone(&semaphore);
        let api_base = api_base.clone();
        let api_key = api_key.clone();

        let handle = tokio::spawn(async move {
            // A closed semaphore means the run is over; the word is reported
            // as failed instead of taking the task down.
            let entry = match semaphore.acquire().await {
                Ok(_permit) => {
                    translate_word(&word, &api_base, &api_key, to_russian, to_english).await
                },
                Err(_) => Err(OrigaError::LlmError {
                    reason: "semaphore closed".to_string(),
                }),
            };

            (word, entry)
        });

        handles.push(handle);
    }

    let results: Vec<(String, Result<crate::api::VocabularyEntry, OrigaError>)> =
        futures::future::join_all(handles)
            .await
            .into_iter()
            // A panicked translation task is logged and left out; the
            // word stays in the invalid list for the next run.
            .filter_map(|r| match r {
                Ok(joined) => Some(joined),
                Err(e) => {
                    tracing::error!(error = %e, "translation task panicked");
                    None
                },
            })
            .collect();
    results
}

pub(super) fn apply_results(
    results: Vec<TranslateResult>,
    chunks: &mut [ChunkFile],
) -> BatchOutcome {
    let mut modified_indices = HashSet::new();
    let mut successfully_processed = Vec::new();
    let mut failed_words = Vec::new();

    let mut batch_updated = 0usize;
    let mut batch_failed = 0usize;

    for (word, result) in results {
        match result {
            Ok(entry) => {
                if entry.russian_translation.is_none() && entry.english_translation.is_none() {
                    tracing::warn!("Empty translation for '{}', keeping in queue", word);
                    batch_failed += 1;
                    failed_words.push(word);
                    continue;
                }

                let mut found = false;
                for (idx, chunk) in chunks.iter_mut().enumerate() {
                    if let Some(translations) = chunk.data.get_mut(&word) {
                        if let Some(obj) = translations.as_object_mut() {
                            if let Some(ru) = &entry.russian_translation {
                                obj.insert(
                                    "russian_translation".to_string(),
                                    serde_json::json!(ru),
                                );
                            }
                            if let Some(en) = &entry.english_translation {
                                obj.insert(
                                    "english_translation".to_string(),
                                    serde_json::json!(en),
                                );
                            }
                            modified_indices.insert(idx);
                            found = true;
                            batch_updated += 1;
                            successfully_processed.push(word.clone());
                            tracing::info!("Updated: {}", word);
                            break;
                        }
                    }
                }

                if !found {
                    tracing::warn!("Word '{}' not found in any chunk, keeping in queue", word);
                    batch_failed += 1;
                    failed_words.push(word);
                }
            },
            Err(e) => {
                tracing::error!("Failed to translate '{}': {}, keeping in queue", word, e);
                batch_failed += 1;
                failed_words.push(word);
            },
        }
    }
    BatchOutcome {
        modified_indices,
        successfully_processed,
        failed_words,
        updated: batch_updated,
        failed: batch_failed,
    }
}
