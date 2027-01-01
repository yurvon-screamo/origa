//! Part of `cdn_provider.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Pure form of the provider policy: a cache hit always wins; a miss
/// goes to the network unless the CDN was already proven unreachable
/// this run (instant refusal instead of a doomed request).
pub fn fetch_decision(cache_hit: bool, cdn_unreachable: bool) -> FetchDecision {
    if cache_hit {
        FetchDecision::ServeFromCache
    } else if cdn_unreachable {
        FetchDecision::FailOffline
    } else {
        FetchDecision::FetchFromNetwork
    }
}
pub(crate) async fn save_response_to_cache(
    cache: &web_sys::Cache,
    path: &str,
    response: &web_sys::Response,
) -> Result<(), OrigaError> {
    let url = cdn_cache_url(path);
    let request =
        web_sys::Request::new_with_str(&url).map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to create cache request: {:?}", e),
        })?;

    JsFuture::from(cache.put_with_request(&request, response))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to save to cache: {:?}", e),
        })?;

    Ok(())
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
/// Network-only text fetch that overwrites the cache entry with the
/// fresh body — the refetch half of the self-heal pair above. The
/// unreachable guard mirrors `FetchDecision::FailOffline`: a CDN proven
/// unreachable must refuse instantly instead of hanging every healed
/// kanji on the full idle deadline.
pub async fn fetch_text_bypassing_cache(path: &str) -> Result<String, OrigaError> {
    if is_cdn_unreachable() {
        tracing::debug!(path = %path, "Bypass fetch refused — CDN unreachable");
        return Err(cdn_unreachable_error(path));
    }

    let (response, text) = fetch_text_from_cdn(path).await?;

    let cache = open_cache().await?;
    if let Err(e) = save_response_to_cache(&cache, path, &response).await {
        tracing::warn!(path = %path, error = ?e, "Failed to cache refreshed text response");
    }

    Ok(text)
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
