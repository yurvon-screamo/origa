//! Base-bundle precache: resource list, concurrent download, downloaded marker.
//! The legacy-JSON cleanup runs only after a >=95% successful pass.

use std::sync::Arc;

use super::PHRASE_BUNDLE_COUNT;
use super::legacy_cleanup::cleanup_legacy_json_cache;
use crate::loaders::dictionary::dict_path;
use crate::repository::cdn_provider;
use futures::stream::{self, StreamExt};
use origa::domain::OrigaError;

const BUNDLE_DOWNLOADED_KEY: &str = "/__origa_bundle_downloaded_v4__";
const CONCURRENCY: usize = 20;

#[derive(Clone, Default)]
pub struct PreCacheProgress {
    pub completed: usize,
    pub total: usize,
    pub current_file: String,
}

#[derive(Clone, Default)]
pub struct DownloadResult {
    pub total: usize,
    pub succeeded: usize,
}

pub fn get_base_bundle_resources() -> Vec<String> {
    let mut resources: Vec<String> = Vec::new();

    resources.extend([
        dict_path("char_def.bin"),
        dict_path("matrix.mtx"),
        dict_path("dict.trie"),
        dict_path("dict.valsidx"),
        dict_path("dict.vals"),
        dict_path("unk.bin"),
        dict_path("dict.wordsidx"),
        dict_path("dict.words"),
        dict_path("metadata.json"),
        "dictionaries/JmdictFurigana.txt".to_string(),
    ]);

    // Deflated blobs replace the raw JSON downloads (uwuwu #1484): the
    // wire format is invisible to the Sentry "Large HTTP payload" detector
    // and several times smaller (NFT-06). The JSON sources stay on the CDN
    // as fallback + released-client source; their precache keys are removed
    // by the legacy cleanup after a successful pass.
    resources.push("dictionary/vocabulary.rkyv".to_string());
    resources.push("dictionary/kanji.rkyv".to_string());
    resources.push("dictionary/kanji_components.rkyv".to_string());
    resources.push("grammar/grammar_v3.rkyv".to_string());
    resources.push("phrases/phrase_index.v3.rkyv".to_string());

    // Phrase data bundles (uwuwu #1451): 6 deflated blobs replace the raw
    // JSON downloads (~5x smaller on the wire). After download,
    // extract_phrase_bundles_to_cache() parses each bundle and stores
    // individual chunks in Cache API so phrase_data_loader gets cache hits
    // without per-chunk CDN requests; the bundle copy is then deleted.
    for i in 0..PHRASE_BUNDLE_COUNT {
        resources.push(format!("phrases/data_bundle_{}.v3.rkyv", i));
    }

    resources.push("pitch/index.rkyv".to_string());

    resources.extend([
        "well_known_set/well_known_sets_meta.json".to_string(),
        "well_known_set/well_known_types_meta.json".to_string(),
        "well_known_set/jlpt_n1.json".to_string(),
        "well_known_set/jlpt_n2.json".to_string(),
        "well_known_set/jlpt_n3.json".to_string(),
        "well_known_set/jlpt_n4.json".to_string(),
        "well_known_set/jlpt_n5.json".to_string(),
    ]);

    // Kanji SVGs are pre-cached on demand via card_precache_loader
    // for only the kanji the user actually studies.
    // Pre-fetching all ~6000+ kanji from the dictionary generates
    // many 404s for rare kanji that have no SVG files on the CDN.

    resources
}

/// Per-file failures are logged (`warn!`) and counted, never fatal: the
/// result carries the tally, so callers route severity themselves
/// (uwuwu#1454 network invariant). Never returns an error — a dead CDN is
/// `succeeded == 0`, not `Err`.
pub async fn batch_download(
    paths: Vec<String>,
    on_progress: impl Fn(PreCacheProgress) + Clone + 'static,
) -> DownloadResult {
    let total = paths.len();
    let completed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let succeeded = Arc::new(std::sync::atomic::AtomicUsize::new(0));

    stream::iter(paths)
        .map(|path| {
            let completed = completed.clone();
            let succeeded = succeeded.clone();
            let on_progress = on_progress.clone();
            async move {
                match cdn_provider::prefetch_to_cache(&path).await {
                    Ok(()) => {
                        succeeded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    },
                    Err(e) => {
                        tracing::warn!(path = %path, error = ?e, "Failed to prefetch");
                    },
                }
                let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                on_progress(PreCacheProgress {
                    completed: done,
                    total,
                    current_file: path,
                });
            }
        })
        .buffer_unordered(CONCURRENCY)
        .collect::<Vec<()>>()
        .await;

    DownloadResult {
        total,
        succeeded: succeeded.load(std::sync::atomic::Ordering::Relaxed),
    }
}

async fn mark_bundle_downloaded() -> Result<(), OrigaError> {
    cdn_provider::store_cache_marker(BUNDLE_DOWNLOADED_KEY, "ok").await
}

pub async fn is_bundle_downloaded() -> bool {
    cdn_provider::is_cached(BUNDLE_DOWNLOADED_KEY).await
}

pub async fn precache_base_bundle(
    on_progress: impl Fn(PreCacheProgress) + Clone + 'static,
) -> Result<DownloadResult, OrigaError> {
    let resources = get_base_bundle_resources();
    tracing::info!("Starting base bundle download: {} files", resources.len());
    let result = batch_download(resources, on_progress).await;

    let success_rate = if result.total > 0 {
        result.succeeded as f64 / result.total as f64
    } else {
        0.0
    };

    if success_rate >= 0.95 {
        mark_bundle_downloaded().await?;
        // Legacy JSON keys are removed only AFTER the successful pass
        // (review contract): during the pass cache-first hits skip them
        // without any network, and each removed key's blob replacement
        // must already be cached — otherwise an offline start would lose
        // its content source.
        cleanup_legacy_json_cache().await;
        tracing::info!(
            "Bundle downloaded: {}/{} succeeded",
            result.succeeded,
            result.total
        );
    } else {
        tracing::warn!(
            "Bundle download incomplete: {}/{} succeeded",
            result.succeeded,
            result.total
        );
    }

    Ok(result)
}
