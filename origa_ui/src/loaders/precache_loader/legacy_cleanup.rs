//! Removal of pre-blob JSON cache keys after a successful precache pass.
//! A key goes only when its blob replacement is already cached.

use super::PHRASE_BUNDLE_COUNT;
use super::phrase_bundles::{phrase_bundle_blob_path, phrase_bundle_json_path};
use crate::loaders::data_loader::VOCABULARY_CHUNK_PATHS;
use crate::repository::cdn_provider;

/// (stale JSON key, blob replacement) pairs for every precache family that
/// moved to blobs. The cleanup contract: a key is removed only when its
/// replacement is already cached — the pair list is the single source of
/// both sides. Offline safety nets beyond the blob: the local vocabulary
/// rkyv cache (data_loader slow path serializes into it) and the runtime
/// JSON re-fetch (online).
pub(super) fn legacy_cleanup_pairs() -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = vec![(
        "phrases/phrase_index.json".to_string(),
        "phrases/phrase_index.v3.rkyv".to_string(),
    )];
    for idx in 0..PHRASE_BUNDLE_COUNT {
        pairs.push((phrase_bundle_json_path(idx), phrase_bundle_blob_path(idx)));
    }
    // Deflated-blob families (uwuwu #1484): vocabulary consumes the
    // chunk_01..11 JSON (the blob builder concatenates them), the rest
    // consume their single JSON source.
    for chunk_path in VOCABULARY_CHUNK_PATHS {
        pairs.push((
            chunk_path.to_string(),
            "dictionary/vocabulary.rkyv".to_string(),
        ));
    }
    pairs.push((
        "dictionary/kanji.json".to_string(),
        "dictionary/kanji.rkyv".to_string(),
    ));
    pairs.push((
        "dictionary/kanji_components.json".to_string(),
        "dictionary/kanji_components.rkyv".to_string(),
    ));
    // Retired dictionaries (uwuwu #3481): a client that loaded the radicals
    // or the IDS structures keeps their JSON in its cache; it goes once
    // the successor blob is cached. The retired blobs stay — a blob is
    // never a cleanup target.
    for retired in ["dictionary/radicals.json", "dictionary/kanji_ids.json"] {
        pairs.push((
            retired.to_string(),
            "dictionary/kanji_components.rkyv".to_string(),
        ));
    }
    pairs.push((
        "grammar/grammar_v3.json".to_string(),
        "grammar/grammar_v3.rkyv".to_string(),
    ));
    pairs.push((
        "pitch/index.json".to_string(),
        "pitch/index.rkyv".to_string(),
    ));
    pairs
}

/// Remove the pre-blob JSON keys after a successful pass. Each key is
/// removed only when its replacement is already cached, so an offline
/// start never loses its content source (review contract: deletion happens
/// after the pass, never before).
pub(super) async fn cleanup_legacy_json_cache() {
    for (path, replacement) in legacy_cleanup_pairs() {
        if !cdn_provider::is_cached(&replacement).await {
            tracing::warn!(
                path = %path,
                replacement = %replacement,
                "Replacement not cached — legacy JSON key kept"
            );
            continue;
        }
        if let Err(e) = cdn_provider::delete_from_cache(&path).await {
            tracing::warn!(path = %path, error = ?e, "Failed to clean up legacy JSON cache key");
        }
    }
}
