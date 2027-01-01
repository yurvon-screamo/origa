//! Part of `part_a.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

pub async fn run_regenerate_invalid(

    input: PathBuf,

    api_base: String,

    api_key: String,

    workers: usize,

    dry_run: bool,

    russian_only: bool,

    english_only: bool,

) -> Result<(), OrigaError> {

    let vocab_path = crate::utils::cdn_dir().join("dictionary");



    let mut invalid_words = load_invalid_words(&input)?;

    if invalid_words.is_empty() {

        tracing::info!("No invalid words found in {}", input.display());

        return Ok(());

    }



    tracing::info!("Found {} invalid words to regenerate", invalid_words.len());



    if dry_run {

        tracing::info!("Dry run — no changes will be made");

        for word in &invalid_words {

            tracing::info!("  Would regenerate: {}", word);

        }

        return Ok(());

    }



    let mut chunks = load_all_chunks(&vocab_path)?;

    tracing::info!("Loaded {} chunk files", chunks.len());



    let to_russian = !english_only;

    let to_english = !russian_only;



    let total = invalid_words.len();

    let batch_size = workers * 20;

    let mut global_processed = 0usize;

    let mut global_updated = 0usize;

    let mut global_failed = 0usize;



    while !invalid_words.is_empty() {

        let batch_end = std::cmp::min(batch_size, invalid_words.len());

        let batch: Vec<String> = invalid_words.drain(..batch_end).collect();

        let batch_total = batch.len();



        tracing::info!(

            "Processing batch of {} words ({}/{} remaining)...",

            batch_total,

            global_processed + batch_total,

            total

        );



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



        let (modified_indices, successfully_processed, failed_words, batch_updated, batch_failed) =
            apply_batch_results(results, &mut chunks);

        save_modified_chunks(&chunks, &modified_indices)?;

        tracing::info!("Saved {} modified chunk files", modified_indices.len());



        // Put failed words back into the queue (at the front, so they're retried first)

        if !failed_words.is_empty() {

            let rest = invalid_words.split_off(0);

            invalid_words = failed_words;

            invalid_words.extend(rest);

        }



        // Rewrite the input JSONL: keep only words still in the queue

        let remaining_words: HashSet<&str> = invalid_words.iter().map(|s| s.as_str()).collect();

        rewrite_jsonl_without_words(&input, &remaining_words)?;

        tracing::info!(

            "Updated input file: {} words removed, {} remaining",

            successfully_processed.len(),

            invalid_words.len()

        );



        global_processed += batch_total;

        global_updated += batch_updated;

        global_failed += batch_failed;



        tracing::info!(

            "Batch complete: {} updated, {} failed. Total progress: {}/{} ({:.1}%)",

            batch_updated,

            batch_failed,

            global_processed,

            total,

            global_processed as f64 / total as f64 * 100.0

        );

    }



    tracing::info!("=== Regeneration Complete ===");

    tracing::info!("Updated: {} words", global_updated);

    tracing::info!("Failed: {} words", global_failed);

    tracing::info!("Input file is now empty (all words processed)");



    Ok(())

}