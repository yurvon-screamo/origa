//! Batch result application for `run_regenerate_invalid`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Applies one batch of translation results to the loaded chunks and
/// partitions the words into updated and failed (kept in queue).
pub(super) fn apply_batch_results(
    results: Vec<(String, Result<crate::api::VocabularyEntry, OrigaError>)>,
    chunks: &mut [super::super::super::ChunkFile],
) -> (HashSet<usize>, Vec<String>, Vec<String>, usize, usize) {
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



        // Save modified chunks to disk
    (modified_indices, successfully_processed, failed_words, batch_updated, batch_failed)
}
