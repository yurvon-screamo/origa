#![allow(clippy::unwrap_used, clippy::expect_used)] // helpers of a WASM test module sit outside `#[test]` bodies
use super::legacy_cleanup::cleanup_legacy_json_cache;
use super::legacy_cleanup::legacy_cleanup_pairs;
use super::phrase_bundles::release_bundle_cache_entries;
use super::phrase_bundles::{phrase_bundle_blob_path, phrase_bundle_json_path};
use crate::repository::cdn_provider;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

async fn prime(paths: &[String]) {
    for path in paths {
        cdn_provider::store_text_in_cache(path, "test")
            .await
            .expect("cache store must succeed in the browser runner");
    }
}

async fn drop_all(paths: &[String]) {
    for path in paths {
        let _ = cdn_provider::delete_from_cache(path).await;
    }
}

#[wasm_bindgen_test]
async fn release_bundle_cache_entries_removes_both_bundle_copies() {
    // Arrange: both the blob and the legacy JSON bundle are cached.
    let paths = vec![phrase_bundle_blob_path(0), phrase_bundle_json_path(0)];
    drop_all(&paths).await;
    prime(&paths).await;
    for path in &paths {
        assert!(
            cdn_provider::is_cached(path).await,
            "precondition: {path} cached"
        );
    }

    // Act
    release_bundle_cache_entries(0).await;

    // Assert: the bundle copy never survives extraction.
    for path in &paths {
        assert!(
            !cdn_provider::is_cached(path).await,
            "bundle copy must be released: {path}"
        );
    }
}

#[wasm_bindgen_test]
async fn cleanup_removes_legacy_keys_when_replacements_are_cached() {
    // Arrange: every replacement cached, every legacy key present.
    let pairs = legacy_cleanup_pairs();
    let replacements: Vec<String> = pairs.iter().map(|(_, r)| r.clone()).collect();
    let legacy: Vec<String> = pairs.iter().map(|(p, _)| p.clone()).collect();
    drop_all(&replacements).await;
    drop_all(&legacy).await;
    prime(&replacements).await;
    prime(&legacy).await;

    // Act
    cleanup_legacy_json_cache().await;

    // Assert: legacy keys gone, replacements intact.
    for path in &legacy {
        assert!(!cdn_provider::is_cached(path).await, "legacy kept: {path}");
    }
    for path in &replacements {
        assert!(
            cdn_provider::is_cached(path).await,
            "replacement must survive cleanup: {path}"
        );
    }
}

#[wasm_bindgen_test]
async fn cleanup_keeps_legacy_key_whose_replacement_is_missing() {
    // Arrange: legacy keys present, replacements absent — the offline
    // source must survive the pass (review contract).
    let pairs = legacy_cleanup_pairs();
    let replacements: Vec<String> = pairs.iter().map(|(_, r)| r.clone()).collect();
    let legacy: Vec<String> = pairs.iter().map(|(p, _)| p.clone()).collect();
    drop_all(&replacements).await;
    drop_all(&legacy).await;
    prime(&legacy).await;

    // Act
    cleanup_legacy_json_cache().await;

    // Assert: nothing was deleted without a live replacement.
    for path in &legacy {
        assert!(
            cdn_provider::is_cached(path).await,
            "legacy key must be kept without its replacement: {path}"
        );
    }
}
