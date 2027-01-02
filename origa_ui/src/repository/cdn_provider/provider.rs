//! Cache-first CDN provider: the CdnProvider impl and the free
//! cache operations the loaders call (purge, prefetch, audio urls).

use crate::core::config::cdn_url;
use origa::domain::OrigaError;
use origa::traits::CdnProvider;
use std::future::Future;
use std::sync::OnceLock;
use wasm_bindgen_futures::JsFuture;

use super::cache::*;
use super::unreachable::{
    FetchDecision, cdn_unreachable_error, fetch_decision, is_cdn_unreachable,
};

pub struct CacheFirstCdnProvider;

static CDN_PROVIDER: OnceLock<CacheFirstCdnProvider> = OnceLock::new();

pub fn cdn() -> &'static CacheFirstCdnProvider {
    CDN_PROVIDER.get_or_init(|| CacheFirstCdnProvider)
}

pub(super) async fn fetch_text_from_cdn(
    path: &str,
) -> Result<(web_sys::Response, String), OrigaError> {
    let url = cdn_url(&ensure_leading_slash(path));
    crate::utils::net_timeout::fetch_text_idle(&url).await
}

pub(super) async fn fetch_bytes_from_cdn(
    path: &str,
) -> Result<(web_sys::Response, Vec<u8>), OrigaError> {
    let url = cdn_url(&ensure_leading_slash(path));
    crate::utils::net_timeout::fetch_bytes_idle(&url).await
}

impl CdnProvider for CacheFirstCdnProvider {
    fn fetch_text(&self, path: &str) -> impl Future<Output = Result<String, OrigaError>> {
        let path = path.to_string();
        async move {
            let cache = open_cache().await?;

            let cache_hit = get_text_from_cache(&cache, &path).await;
            if fetch_decision(cache_hit.is_some(), is_cdn_unreachable())
                == FetchDecision::FailOffline
            {
                tracing::debug!(path = %path, "Cache miss, CDN unreachable — refusing");
                return Err(cdn_unreachable_error(&path));
            }
            if let Some(text) = cache_hit {
                tracing::debug!(path = %path, "Cache hit (text)");
                return Ok(text);
            }

            tracing::debug!(path = %path, "Cache miss, fetching from CDN");
            let (response, text) = fetch_text_from_cdn(&path).await?;

            if let Err(e) = save_response_to_cache(&cache, &path, &response).await {
                tracing::warn!(path = %path, error = ?e, "Failed to cache text response");
            }

            Ok(text)
        }
    }

    fn fetch_bytes(&self, path: &str) -> impl Future<Output = Result<Vec<u8>, OrigaError>> {
        let path = path.to_string();
        async move {
            let cache = open_cache().await?;

            let cache_hit = get_bytes_from_cache(&cache, &path).await;
            if fetch_decision(cache_hit.is_some(), is_cdn_unreachable())
                == FetchDecision::FailOffline
            {
                tracing::debug!(path = %path, "Cache miss, CDN unreachable — refusing");
                return Err(cdn_unreachable_error(&path));
            }
            if let Some(bytes) = cache_hit {
                tracing::debug!(path = %path, "Cache hit (bytes)");
                return Ok(bytes);
            }

            tracing::debug!(path = %path, "Cache miss, fetching from CDN");
            let (response, bytes) = fetch_bytes_from_cdn(&path).await?;

            if let Err(e) = save_response_to_cache(&cache, &path, &response).await {
                tracing::warn!(path = %path, error = ?e, "Failed to cache bytes response");
            }

            Ok(bytes)
        }
    }
}

/// Removes one entry from the CDN cache. Used by content-specific
/// self-heal paths (kanji art / JLPT bundles): a poisoned cache body
/// (HTTP 200 the origin never produced) never revalidates under the
/// cache-first policy, so the healer purges the entry explicitly. The
/// purge runs BEFORE the network refetch so the poison is gone from the
/// cache even when the refetch fails offline — the next read is then an
/// honest cache miss instead of the same garbage.
pub async fn purge_entry(path: &str) -> Result<(), OrigaError> {
    let cache = open_cache().await?;
    JsFuture::from(cache.delete_with_str(&cdn_cache_url(path)))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to delete cache entry: {e:?}"),
        })?;
    Ok(())
}

/// Purge half of the stale-blob heal (uwuwu #1484): vocabulary/pitch
/// loaders purge a stale-generation entry before the refetch. The Cache
/// API exists only under wasm; native builds (cargo test) get a no-op so
/// the heal exercises its refetch half against injected providers.
#[cfg(target_arch = "wasm32")]
pub async fn purge_stale_blob_entry(path: &str) {
    if let Err(e) = purge_entry(path).await {
        tracing::warn!(path = %path, error = ?e, "Stale blob cache purge failed (best-effort)");
    }
}

pub fn get_cached_blob_url(path: &str) -> Option<String> {
    let key = ensure_leading_slash(path);
    let cache = blob_url_cache().lock().ok()?;
    cache.get(&key).cloned()
}

/// Derive the Blob MIME type from the CDN path extension. Hardcoding
/// `audio/opus` couples decoding to a CDN filename convention; if a non-opus
/// record ever lands on the CDN the decoder would break silently. Falling back
/// to `audio/opus` matches the current CDN content while keeping other formats
/// decodeable if they appear.
pub(super) fn mime_type_for_path(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("opus") => "audio/opus",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("ogg") | Some("oga") => "audio/ogg",
        Some("m4a") | Some("mp4") | Some("aac") => "audio/mp4",
        Some("webm") => "audio/webm",
        _ => "audio/opus",
    }
}

pub async fn prefetch_blob_url(path: &str) -> Result<String, OrigaError> {
    let key = ensure_leading_slash(path);

    if let Some(blob_url) = get_cached_blob_url(&key) {
        return Ok(blob_url);
    }

    let bytes = cdn().fetch_bytes(&key).await?;

    let blob_options = web_sys::BlobPropertyBag::new();
    blob_options.set_type(mime_type_for_path(&key));

    let uint8_array = js_sys::Uint8Array::new_with_length(bytes.len() as u32);
    uint8_array.copy_from(&bytes);
    let parts = js_sys::Array::of1(&uint8_array);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &blob_options)
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to create audio Blob: {:?}", e),
        })?;

    let blob_url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| {
        OrigaError::RepositoryError {
            reason: format!("Failed to create blob URL: {:?}", e),
        }
    })?;

    {
        let mut cache = blob_url_cache()
            .lock()
            .map_err(|e| OrigaError::RepositoryError {
                reason: format!("Failed to lock blob URL cache: {:?}", e),
            })?;
        cache.insert(key, blob_url.clone());
    }

    Ok(blob_url)
}

/// Resolve a playable audio URL for the given CDN path.
///
/// # Bug A root cause (see module-level `tests` doc)
///
/// The Railway Hikari reverse proxy gzip-encodes `.opus` responses on-the-fly,
/// and Chromium's `<audio>` element does not apply transport decompression —
/// feeding the raw gzip bytes to the Opus decoder yields
/// `ERR_CONTENT_DECODING_FAILED`. The only correct way to feed `<audio>` is
/// therefore a `blob:` URL produced from `fetch()`-decompressed bytes.
///
/// # Contract
///
/// Returns `Some(blob_url)` only when the blob URL has already been materialised
/// in the in-memory cache; returns `None` otherwise. Callers MUST NOT
/// substitute the CDN URL when this returns `None`: they must either await
/// `prefetch_blob_url` directly (preferred for playback paths) or fall back to
/// TTS. This function is a **pure synchronous lookup** with no side effects —
/// callers own the async prefetch, which avoids a double-fetch race when a
/// consumer needs the blob URL reactively.
pub fn resolve_audio_url(path: &str) -> Option<String> {
    let key = ensure_leading_slash(path);
    get_cached_blob_url(&key)
}

pub async fn prefetch_to_cache(path: &str) -> Result<(), OrigaError> {
    let cache = open_cache().await?;
    let key = ensure_leading_slash(path);

    let existing = JsFuture::from(cache.match_with_str(&cdn_cache_url(&key)))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Cache match failed: {:?}", e),
        })?;
    if !existing.is_null() && !existing.is_undefined() {
        return Ok(());
    }

    let url = cdn_url(&key);
    // Idle-deadline fetch (ADR-053): a dead network must not hang a
    // prefetch. The rebuilt response keeps the content type, so cached
    // audio still decodes via blob: URLs.
    let fetched = crate::utils::net_timeout::fetch_idle(
        &url,
        crate::utils::net_timeout::DEFAULT_IDLE_TIMEOUT_MS,
    )
    .await?;

    let request = web_sys::Request::new_with_str(&cdn_cache_url(&key)).map_err(|e| {
        OrigaError::RepositoryError {
            reason: format!("Failed to create request: {:?}", e),
        }
    })?;

    JsFuture::from(cache.put_with_request(&request, &fetched.response))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to cache: {:?}", e),
        })?;

    Ok(())
}

pub async fn is_cached(path: &str) -> bool {
    let Ok(cache) = open_cache().await else {
        return false;
    };
    let key = ensure_leading_slash(path);
    let Ok(result) = JsFuture::from(cache.match_with_str(&cdn_cache_url(&key))).await else {
        return false;
    };
    !result.is_null() && !result.is_undefined()
}

/// Delete a single entry from the CDN Cache API (uwuwu #1451): precache
/// cleanup removes legacy phrase JSON keys after their blob replacements
/// are cached, so the double-stored bundle copies stop occupying the
/// storage budget. Best-effort by contract — callers log failures.
pub async fn delete_from_cache(path: &str) -> Result<(), OrigaError> {
    let cache = open_cache().await?;
    let url = cdn_cache_url(&ensure_leading_slash(path));
    let request =
        web_sys::Request::new_with_str(&url).map_err(|e| OrigaError::RepositoryError {
            reason: format!(
                "Failed to create cache delete request for {path:?}: {:?}",
                e
            ),
        })?;
    JsFuture::from(cache.delete_with_request(&request))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to delete {path:?} from cache: {:?}", e),
        })?;
    Ok(())
}

/// Store arbitrary text in the CDN Cache API under the given path.
/// Used by bundle extraction: download a bundle, parse it, then store
/// individual chunks in cache so that lazy readers (phrase_data_loader)
/// get cache hits without individual CDN requests.
pub async fn store_text_in_cache(path: &str, text: &str) -> Result<(), OrigaError> {
    let cache = open_cache().await?;
    let key = ensure_leading_slash(path);
    let response = web_sys::Response::new_with_opt_str(Some(text)).map_err(|e| {
        OrigaError::RepositoryError {
            reason: format!("Failed to create response for cache store: {:?}", e),
        }
    })?;
    let request = web_sys::Request::new_with_str(&cdn_cache_url(&key)).map_err(|e| {
        OrigaError::RepositoryError {
            reason: format!("Failed to create request: {:?}", e),
        }
    })?;
    JsFuture::from(cache.put_with_request(&request, &response))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to store in cache: {:?}", e),
        })?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn purge_stale_blob_entry(_path: &str) {}
