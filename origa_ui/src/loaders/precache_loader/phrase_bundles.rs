//! Phrase data bundles: blob-first load with JSON fallback, extraction
//! into the Cache API, and release of the bundle copies afterwards.

use super::PHRASE_BUNDLE_COUNT;
use crate::repository::cache_manager::guard_expectation_for;
use crate::repository::cdn_provider;
use origa::dictionary::cdn_blob::{self, guard_matches, split_blob};
use origa::dictionary::phrase::index_version;
use origa::dictionary::precompute_blob::inflate_blob;
use origa::domain::OrigaError;
use origa::traits::CdnProvider;

/// After downloading phrase data bundles, extract individual chunks into
/// Cache API. This lets phrase_data_loader.rs work unchanged (cache hits).
///
/// Each bundle is `{"p0000": [...], "p0001": [...], ...}`.
/// We store each value under `phrases/data/p0000.json?v=HASH` so the cache
/// key matches what phrase_data_loader fetches. The bundle copy itself is
/// released after extraction — the per-chunk entries are the only readers
/// ever needed again.
pub async fn extract_phrase_bundles_to_cache() -> Result<usize, OrigaError> {
    let cdn = cdn_provider();
    let (_, hash) = index_version();
    let mut extracted = 0usize;

    for bundle_idx in 0..PHRASE_BUNDLE_COUNT {
        let chunks = match load_bundle_chunks_via(cdn, bundle_idx).await {
            Ok(chunks) => chunks,
            Err(e) => {
                tracing::warn!(
                    bundle = bundle_idx,
                    error = ?e,
                    "Failed to load phrase data bundle for extraction, skipping"
                );
                continue;
            },
        };

        for (chunk_key, chunk_value) in &chunks {
            let cache_path = format!("phrases/data/{}.json?v={}", chunk_key, hash);
            let chunk_text = match serde_json::to_string(chunk_value) {
                Ok(t) => t,
                Err(e) => {
                    tracing::warn!(chunk = %chunk_key, error = %e, "Failed to serialize phrase chunk, skipping");
                    continue;
                },
            };
            if let Err(e) = cdn_provider::store_text_in_cache(&cache_path, &chunk_text).await {
                tracing::warn!(
                    chunk = %chunk_key,
                    error = ?e,
                    "Failed to store phrase chunk in cache during extraction"
                );
            } else {
                extracted += 1;
            }
        }

        release_bundle_cache_entries(bundle_idx).await;

        tracing::info!(
            bundle = bundle_idx,
            chunks = chunks.len(),
            "Extracted phrase data bundle to cache"
        );
    }

    tracing::info!(
        total_extracted = extracted,
        "Phrase data extraction complete"
    );
    Ok(extracted)
}

pub(super) fn phrase_bundle_json_path(bundle_idx: usize) -> String {
    format!("phrases/data_bundle_{}.json", bundle_idx)
}

pub(super) fn phrase_bundle_blob_path(bundle_idx: usize) -> String {
    format!("phrases/data_bundle_{}.v3.rkyv", bundle_idx)
}

/// Blob first (uwuwu #1451): precache stores deflated bundle blobs; the
/// legacy JSON bundle remains the fallback for a stale/unavailable blob
/// (deploy window, old cache) — the same layering as the phrase index.
pub(super) async fn load_bundle_chunks_via<P: CdnProvider>(
    cdn: &P,
    bundle_idx: usize,
) -> Result<std::collections::BTreeMap<String, serde_json::Value>, OrigaError> {
    match cdn.fetch_bytes(&phrase_bundle_blob_path(bundle_idx)).await {
        Ok(deflated) => match phrase_bundle_chunks_from_blob(&deflated, bundle_idx) {
            Ok(chunks) => return Ok(chunks),
            Err(e) => tracing::warn!(
                bundle = bundle_idx,
                error = ?e,
                "Phrase bundle blob rejected, falling back to JSON"
            ),
        },
        Err(e) => tracing::warn!(
            bundle = bundle_idx,
            error = ?e,
            "Phrase bundle blob unavailable, falling back to JSON"
        ),
    }

    let json = cdn.fetch_text(&phrase_bundle_json_path(bundle_idx)).await?;
    parse_phrase_bundle_json(&json, bundle_idx)
}

fn parse_phrase_bundle_json(
    json: &str,
    bundle_idx: usize,
) -> Result<std::collections::BTreeMap<String, serde_json::Value>, OrigaError> {
    serde_json::from_str(json).map_err(|e| OrigaError::PhraseParseError {
        reason: format!("failed to parse phrase data bundle {bundle_idx}: {e}"),
    })
}

/// Pure blob-to-chunks core: inflate, validate the header, verify the
/// manifest guard and parse the generic JSON payload. The guard binds the
/// blob to phrases/data_bundle_N.json — a VERSIONED_FILES path that always
/// ships in the client manifest (review round 2: chunk-file paths do NOT —
/// phrases/data is a SYNC_DIR, so a chunk-based guard is a guaranteed
/// Mismatch and a silent ~80 MB JSON re-download on every precache pass).
fn phrase_bundle_chunks_from_blob(
    deflated: &[u8],
    bundle_idx: usize,
) -> Result<std::collections::BTreeMap<String, serde_json::Value>, OrigaError> {
    let inflated = inflate_blob(deflated).map_err(|e| OrigaError::PhraseParseError {
        reason: format!("phrase bundle {bundle_idx} blob not deflated ({e:?})"),
    })?;
    let (header, payload) = split_blob(&inflated).map_err(|e| OrigaError::PhraseParseError {
        reason: format!("phrase bundle {bundle_idx} blob header invalid: {e}"),
    })?;
    let source_path = phrase_bundle_json_path(bundle_idx);
    let expectation = guard_expectation_for(&[&source_path]);
    phrase_bundle_chunks_with_expectation(&header, &expectation, payload, bundle_idx)
}

/// Testable core: guard first, parse after — the process manifest is a
/// OnceLock the unit tests cannot prime per-case (phrase_loader pattern).
pub(super) fn phrase_bundle_chunks_with_expectation(
    header: &cdn_blob::BlobHeader,
    expectation: &cdn_blob::GuardExpectation,
    payload: &[u8],
    bundle_idx: usize,
) -> Result<std::collections::BTreeMap<String, serde_json::Value>, OrigaError> {
    if !guard_matches(header, expectation) {
        return Err(OrigaError::PhraseParseError {
            reason: "phrase data bundle blob stale relative to manifest".to_string(),
        });
    }
    let json = std::str::from_utf8(payload).map_err(|e| OrigaError::PhraseParseError {
        reason: format!("phrase bundle {bundle_idx} blob payload is not UTF-8: {e}"),
    })?;
    parse_phrase_bundle_json(json, bundle_idx)
}

/// Release the bundle copy once its chunks are cached: the blob entry
/// (and a legacy JSON entry from a previous layout) are never read again —
/// extraction is the only reader. Without this the bundle JSON and the
/// extracted chunks sit in Cache Storage twice (~158 MB combined).
pub(super) async fn release_bundle_cache_entries(bundle_idx: usize) {
    for path in [
        phrase_bundle_blob_path(bundle_idx),
        phrase_bundle_json_path(bundle_idx),
    ] {
        if let Err(e) = cdn_provider::delete_from_cache(&path).await {
            tracing::warn!(path = %path, error = ?e, "Failed to release phrase bundle cache entry");
        }
    }
}
