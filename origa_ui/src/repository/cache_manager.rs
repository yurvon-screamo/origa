use std::collections::HashMap;
use std::sync::OnceLock;

use origa::dictionary::cdn_blob::{GuardExpectation, guard_expectation};
use origa::domain::OrigaError;
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::JsFuture;

#[cfg(target_arch = "wasm32")]
use super::cdn_provider::{CDN_CACHE_NAME, cdn_cache_url};
#[cfg(target_arch = "wasm32")]
use super::dictionary_cache::{DICTIONARY_FILES_CACHE_NAME, VOCABULARY_CACHE_NAME};
#[cfg(target_arch = "wasm32")]
const MANIFEST_CACHE_KEY: &str = "__origa_cache_manifest__";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheManifest {
    pub version: u32,
    pub files: HashMap<String, String>,
}

/// The remote manifest fetched by the last `check_and_invalidate` run.
/// Kept process-globally so CDN-blob loaders can verify their blob's
/// `manifest_guard` against the manifest hashes without a second download.
/// Native builds never populate it (manifest check is a no-op there).
static REMOTE_MANIFEST: OnceLock<CacheManifest> = OnceLock::new();

/// Guard expectation for a CDN blob whose sources live at `paths`.
///
/// `Unavailable` when no manifest was fetched (offline / failed fetch): the
/// blob is trusted at the same level as any other cache entry. When the
/// manifest exists but any source path is absent, the result is a mismatch
/// (conservative fallback).
pub fn guard_expectation_for(paths: &[&str]) -> GuardExpectation {
    guard_expectation_from_manifest(REMOTE_MANIFEST.get(), paths)
}

/// Pure form of [`guard_expectation_for`] — testable without a fetched
/// manifest.
pub fn guard_expectation_from_manifest(
    manifest: Option<&CacheManifest>,
    paths: &[&str],
) -> GuardExpectation {
    let hashes_by_path = manifest.map(|m| {
        paths
            .iter()
            .map(|p| m.files.get(*p).cloned())
            .collect::<Vec<_>>()
    });
    guard_expectation(hashes_by_path.as_deref())
}

/// Manifest hash for `path` from the remote manifest fetched by the last
/// `check_and_invalidate` run. `None` when no manifest is available
/// (native build, offline start, failed fetch) or the path is untracked —
/// callers must treat it as "cannot verify, trust the cache".
pub fn remote_hash_for(path: &str) -> Option<&'static str> {
    let manifest = REMOTE_MANIFEST.get()?;
    manifest.files.get(path).map(String::as_str)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn check_and_invalidate() -> Result<(), OrigaError> {
    Ok(())
}

/// Native no-op: the browser probe does not exist outside WASM.
#[cfg(not(target_arch = "wasm32"))]
pub async fn probe_manifest_reachable() -> bool {
    true
}

#[cfg(target_arch = "wasm32")]
pub async fn check_and_invalidate() -> Result<(), OrigaError> {
    let remote = match fetch_remote_manifest().await {
        Ok(m) => m,
        Err(e) => {
            // An HTTP status means the server answered (alive CDN, broken
            // manifest) — content may still be downloadable. Everything
            // else (refusal, idle timeout) is a network-level failure:
            // record the verdict so cache misses refuse instantly.
            if !error_reason_starts_with_http(&e) {
                super::cdn_provider::mark_cdn_unreachable(&format!("manifest fetch: {e}"));
            }
            tracing::warn!(error = ?e, "Failed to fetch remote manifest, skipping invalidation");
            return Ok(());
        },
    };

    let _ = REMOTE_MANIFEST.set(remote.clone());

    let cache = open_cdn_cache().await?;

    let local = get_local_manifest(&cache).await;

    let Some(local) = local else {
        let all_paths: Vec<String> = remote.files.keys().cloned().collect();
        invalidate_stale_entries(&cache, &all_paths).await;

        let has_dict = all_paths.iter().any(|p| p.starts_with("dictionaries/"));
        if has_dict {
            if let Err(e) = invalidate_dictionary_files().await {
                tracing::warn!(error = ?e, "Failed to invalidate dictionary file cache");
            }
        }

        let has_vocab = all_paths.iter().any(|p| p.starts_with("dictionary/chunk_"));
        if has_vocab {
            if let Err(e) = invalidate_cached_vocabulary().await {
                tracing::warn!(error = ?e, "Failed to invalidate cached vocabulary");
            }
        }

        save_local_manifest(&cache, &remote).await?;
        tracing::info!(
            invalidated = all_paths.len(),
            "First run — cleared pre-manifest cache entries"
        );
        return Ok(());
    };

    let stale = find_stale_entries(&local, &remote);

    if stale.is_empty() {
        save_local_manifest(&cache, &remote).await?;
        tracing::debug!("No stale entries, manifest updated");
        return Ok(());
    }

    invalidate_stale_entries(&cache, &stale).await;

    let has_dict_stale = stale.iter().any(|p| p.starts_with("dictionaries/"));
    if has_dict_stale {
        if let Err(e) = invalidate_dictionary_files().await {
            tracing::warn!(error = ?e, "Failed to invalidate dictionary file cache");
        }
    }

    let has_vocab_stale = stale.iter().any(|p| p.starts_with("dictionary/chunk_"));
    if has_vocab_stale {
        if let Err(e) = invalidate_cached_vocabulary().await {
            tracing::warn!(error = ?e, "Failed to invalidate cached vocabulary");
        }
    }

    save_local_manifest(&cache, &remote).await?;

    tracing::info!(stale_count = stale.len(), "Cache invalidated");

    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn build_manifest_url() -> String {
    let base = env!("ORIGA_CDN_BASE_URL").trim_end_matches('/');
    let d = js_sys::Date::new_0();
    let date = format!(
        "{:04}{:02}{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    );
    format!("{}/manifest.json?t={}", base, date)
}

/// A short HEAD probe of the manifest URL: any HTTP status (even 405
/// Method Not Allowed on proxies that dislike HEAD) proves the CDN is
/// reachable; a refusal or an idle timeout proves it is not and records
/// the [`super::cdn_provider::mark_cdn_unreachable`] verdict.
///
/// `navigator.onLine` lies on WKWebView custom schemes in both
/// directions, so it only decides WHETHER to probe — never the verdict
/// itself (ADR-053).
#[cfg(target_arch = "wasm32")]
pub async fn probe_manifest_reachable() -> bool {
    const PROBE_IDLE_MS: u32 = 2_000;

    let init = web_sys::RequestInit::new();
    init.set_method("HEAD");

    let url = build_manifest_url();
    match crate::utils::net_timeout::send_request_idle(&url, &init, PROBE_IDLE_MS).await {
        Ok(_) => true,
        Err(e) => {
            super::cdn_provider::mark_cdn_unreachable(&format!("probe: {e}"));
            tracing::debug!(error = ?e, "CDN probe failed");
            false
        },
    }
}

/// Whether the error is an HTTP-status failure (the server answered)
/// rather than a transport-level one.
#[cfg(any(target_arch = "wasm32", test))]
fn error_reason_starts_with_http(error: &OrigaError) -> bool {
    matches!(
        error,
        OrigaError::NetworkError { reason, .. } if reason.starts_with("HTTP")
    )
}

#[cfg(test)]
mod http_classifier_tests {
    use super::error_reason_starts_with_http;
    use origa::domain::OrigaError;

    fn network(reason: &str) -> OrigaError {
        OrigaError::NetworkError {
            url: "probe".to_string(),
            reason: reason.to_string(),
        }
    }

    // Contract: the classifier feeds the unreachable verdict in
    // check_and_invalidate — an answered status must NOT mark the CDN
    // dead (content may still be downloadable), while stalls and
    // refusals must. Coupled to the `format!("HTTP {status}")` reason
    // of utils/net_timeout.rs — edit both together.
    #[test]
    fn http_status_failures_mean_an_alive_server() {
        assert!(error_reason_starts_with_http(&network("HTTP 404")));
        assert!(error_reason_starts_with_http(&network("HTTP 500")));
    }

    #[test]
    fn transport_failures_are_not_http_statuses() {
        assert!(!error_reason_starts_with_http(&network(
            "Failed to fetch: TypeError"
        )));
        assert!(!error_reason_starts_with_http(&network(
            "idle timeout after 10000 ms without data"
        )));
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_remote_manifest() -> Result<CacheManifest, OrigaError> {
    let url = build_manifest_url();

    // Idle-deadline fetch (ADR-053): a dead network must surface as a
    // quick warning ("skipping invalidation"), never hang the startup
    // pipeline before Stage 1.
    let (_response, text_str) = crate::utils::net_timeout::fetch_text_idle(&url).await?;

    serde_json::from_str(&text_str).map_err(|e| OrigaError::RepositoryError {
        reason: format!("manifest parse: Failed to parse manifest JSON: {:?}", e),
    })
}

#[cfg(target_arch = "wasm32")]
async fn open_cdn_cache() -> Result<web_sys::Cache, OrigaError> {
    let window = web_sys::window().ok_or_else(|| OrigaError::RepositoryError {
        reason: "No window found".to_string(),
    })?;

    let caches = window.caches().map_err(|e| OrigaError::RepositoryError {
        reason: format!("Cache API not available: {:?}", e),
    })?;

    let cache = JsFuture::from(caches.open(CDN_CACHE_NAME))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to open CDN cache: {:?}", e),
        })?;

    cache.dyn_into().map_err(|e| OrigaError::RepositoryError {
        reason: format!("Failed to cast Cache: {:?}", e),
    })
}

#[cfg(target_arch = "wasm32")]
async fn get_local_manifest(cache: &web_sys::Cache) -> Option<CacheManifest> {
    let result = JsFuture::from(cache.match_with_str(&cdn_cache_url(MANIFEST_CACHE_KEY)))
        .await
        .ok()?;

    if result.is_null() || result.is_undefined() {
        return None;
    }

    let response: web_sys::Response = result.dyn_into().ok()?;
    if !response.ok() {
        return None;
    }

    let text = JsFuture::from(response.text().ok()?).await.ok()?;
    let text_str = text.as_string()?;

    serde_json::from_str(&text_str)
        .map_err(|e| {
            tracing::warn!(error = ?e, "Failed to parse local manifest");
            e
        })
        .ok()
}

#[cfg(any(target_arch = "wasm32", test))]
fn find_stale_entries(local: &CacheManifest, remote: &CacheManifest) -> Vec<String> {
    local
        .files
        .iter()
        .filter(|(path, local_hash)| match remote.files.get(*path) {
            Some(remote_hash) => *local_hash != remote_hash,
            None => true,
        })
        .map(|(path, _)| path.clone())
        .collect()
}

#[cfg(target_arch = "wasm32")]
async fn invalidate_stale_entries(cache: &web_sys::Cache, stale_paths: &[String]) {
    for path in stale_paths {
        match JsFuture::from(cache.delete_with_str(&cdn_cache_url(path))).await {
            Ok(result) => {
                let deleted = result.is_truthy();
                tracing::debug!(path = %path, deleted = deleted, "Cache entry invalidation");
            },
            Err(e) => {
                tracing::warn!(path = %path, error = ?e, "Failed to delete cache entry");
            },
        }
    }
}

/// Invalidate the raw dictionary-file cache (introduced when the app switched
/// to raw lindera dictionary files) so the next
/// load fetches fresh files from the CDN.
#[cfg(target_arch = "wasm32")]
async fn invalidate_dictionary_files() -> Result<(), OrigaError> {
    let window = web_sys::window().ok_or_else(|| OrigaError::RepositoryError {
        reason: "No window found".to_string(),
    })?;

    let caches = window.caches().map_err(|e| OrigaError::RepositoryError {
        reason: format!("Cache API not available: {:?}", e),
    })?;

    let _ = JsFuture::from(caches.delete(DICTIONARY_FILES_CACHE_NAME)).await;

    tracing::info!("Invalidated dictionary file cache");
    Ok(())
}

/// Invalidate the cached VocabularyDatabase entry so the next load fetches
/// fresh JSON chunks from CDN and re-parses.
#[cfg(target_arch = "wasm32")]
async fn invalidate_cached_vocabulary() -> Result<(), OrigaError> {
    let window = web_sys::window().ok_or_else(|| OrigaError::RepositoryError {
        reason: "No window found".to_string(),
    })?;

    let caches = window.caches().map_err(|e| OrigaError::RepositoryError {
        reason: format!("Cache API not available: {:?}", e),
    })?;

    let cache = JsFuture::from(caches.open(VOCABULARY_CACHE_NAME))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to open vocabulary cache: {:?}", e),
        })?;

    let cache: web_sys::Cache = cache.dyn_into().map_err(|e| OrigaError::RepositoryError {
        reason: format!("Failed to cast Cache: {:?}", e),
    })?;

    let cache_key =
        super::cdn_provider::cdn_cache_url(super::dictionary_cache::VOCABULARY_CACHE_KEY);
    JsFuture::from(cache.delete_with_str(&cache_key))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to delete vocabulary cache: {:?}", e),
        })?;

    tracing::info!("Invalidated cached vocabulary");
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn save_local_manifest(
    cache: &web_sys::Cache,
    manifest: &CacheManifest,
) -> Result<(), OrigaError> {
    let json = serde_json::to_string(manifest).map_err(|e| OrigaError::RepositoryError {
        reason: format!("Failed to serialize manifest: {:?}", e),
    })?;

    let blob_parts = js_sys::Array::new();
    blob_parts.push(&wasm_bindgen::JsValue::from_str(&json));

    let blob_property_bag = web_sys::BlobPropertyBag::new();
    blob_property_bag.set_type("application/json");

    let blob = web_sys::Blob::new_with_str_sequence_and_options(&blob_parts, &blob_property_bag)
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to create manifest blob: {:?}", e),
        })?;

    let response_init = web_sys::ResponseInit::new();
    response_init.set_status(200);
    response_init.set_status_text("OK");

    let response = web_sys::Response::new_with_opt_blob_and_init(Some(&blob), &response_init)
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to create manifest response: {:?}", e),
        })?;

    let request =
        web_sys::Request::new_with_str(&cdn_cache_url(MANIFEST_CACHE_KEY)).map_err(|e| {
            OrigaError::RepositoryError {
                reason: format!("Failed to create manifest request: {:?}", e),
            }
        })?;

    JsFuture::from(cache.put_with_request(&request, &response))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to save manifest to cache: {:?}", e),
        })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_hash_for_is_none_without_fetched_manifest() {
        // Native builds never populate REMOTE_MANIFEST (check_and_invalidate
        // is a no-op there) — the accessor must degrade to "cannot verify",
        // which fetch_text_verified maps to "trust the cache".
        assert_eq!(remote_hash_for("counters/counters.json"), None);
    }

    #[test]
    fn find_stale_entries_detects_changed_hash() {
        let mut local_files = HashMap::new();
        local_files.insert("a.json".to_string(), "hash_a_v1".to_string());
        local_files.insert("b.json".to_string(), "hash_b_v1".to_string());

        let mut remote_files = HashMap::new();
        remote_files.insert("a.json".to_string(), "hash_a_v2".to_string());
        remote_files.insert("b.json".to_string(), "hash_b_v1".to_string());

        let local = CacheManifest {
            version: 1,
            files: local_files,
        };
        let remote = CacheManifest {
            version: 2,
            files: remote_files,
        };

        let stale = find_stale_entries(&local, &remote);
        assert_eq!(stale, vec!["a.json"]);
    }

    #[test]
    fn find_stale_entries_detects_removed_path() {
        let mut local_files = HashMap::new();
        local_files.insert("a.json".to_string(), "hash_a".to_string());
        local_files.insert("removed.json".to_string(), "hash_r".to_string());

        let mut remote_files = HashMap::new();
        remote_files.insert("a.json".to_string(), "hash_a".to_string());

        let local = CacheManifest {
            version: 1,
            files: local_files,
        };
        let remote = CacheManifest {
            version: 2,
            files: remote_files,
        };

        let stale = find_stale_entries(&local, &remote);
        assert_eq!(stale, vec!["removed.json"]);
    }

    #[test]
    fn find_stale_entries_empty_when_no_changes() {
        let mut files = HashMap::new();
        files.insert("a.json".to_string(), "hash_a".to_string());

        let local = CacheManifest {
            version: 1,
            files: files.clone(),
        };
        let remote = CacheManifest { version: 2, files };

        let stale = find_stale_entries(&local, &remote);
        assert!(stale.is_empty());
    }

    #[test]
    fn find_stale_entries_empty_when_local_is_empty() {
        let local = CacheManifest {
            version: 1,
            files: HashMap::new(),
        };
        let mut remote_files = HashMap::new();
        remote_files.insert("a.json".to_string(), "hash_a".to_string());

        let remote = CacheManifest {
            version: 2,
            files: remote_files,
        };

        let stale = find_stale_entries(&local, &remote);
        assert!(stale.is_empty());
    }

    fn manifest_with(hashes: &[(&str, &str)]) -> CacheManifest {
        CacheManifest {
            version: 1,
            files: hashes
                .iter()
                .map(|(path, hash)| (path.to_string(), hash.to_string()))
                .collect(),
        }
    }

    #[test]
    fn guard_expectation_is_unavailable_without_fetched_manifest() {
        let expectation = guard_expectation_from_manifest(None, &["dictionaries/x.txt"]);

        assert_eq!(expectation, GuardExpectation::Unavailable);
    }

    #[test]
    fn guard_expectation_derives_from_all_manifest_hashes() {
        let manifest = manifest_with(&[("dictionaries/x.txt", "aa"), ("dictionary/y.json", "bb")]);
        let expected = origa::dictionary::cdn_blob::manifest_guard_from_hex_hashes(&["aa", "bb"]);

        let expectation = guard_expectation_from_manifest(
            Some(&manifest),
            &["dictionaries/x.txt", "dictionary/y.json"],
        );

        assert_eq!(expectation, GuardExpectation::Expect(expected));
    }

    #[test]
    fn guard_expectation_is_mismatch_when_a_source_path_is_missing() {
        let manifest = manifest_with(&[("dictionaries/x.txt", "aa")]);

        let expectation = guard_expectation_from_manifest(
            Some(&manifest),
            &["dictionaries/x.txt", "dictionary/missing.json"],
        );

        assert_eq!(expectation, GuardExpectation::Mismatch);
    }
}
