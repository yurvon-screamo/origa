//! Regenerate invalid dictionary entries: re-translate the words a
//! validation run marked invalid, patch them into the dictionary
//! chunks, and shrink the progress JSONL as words succeed. The
//! progress file, the chunk store and one batch's translate+apply
//! live in submodules; this root owns the queue loop.

mod batch_apply;
mod chunk_store;
mod progress_jsonl;

use std::collections::HashSet;
use std::path::PathBuf;

use origa::domain::OrigaError;

use batch_apply::{BatchOutcome, apply_results, translate_batch};
use chunk_store::{load_all_chunks, save_modified_chunks};
use progress_jsonl::{load_invalid_words, rewrite_jsonl_without_words};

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
        let results = translate_batch(
            batch,
            workers,
            api_base.clone(),
            api_key.clone(),
            to_russian,
            to_english,
        )
        .await;
        let BatchOutcome {
            modified_indices,
            successfully_processed,
            failed_words,
            updated: batch_updated,
            failed: batch_failed,
        } = apply_results(results, &mut chunks);

        // Save modified chunks to disk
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
