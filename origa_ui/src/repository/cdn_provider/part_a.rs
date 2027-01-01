//! Part of `cdn_provider.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
/// Deflated-rkyv blob read path with the stale-generation heal (uwuwu
/// #1484), shared by the vocabulary and pitch loaders: fetch, validate
/// through `view_of` (inflate → per-family schema → guard → zero-copy
/// access); a stale generation purges the cache entry and refetches once —
/// cache-first would serve it forever, online the refetch is an honest
/// cache miss, offline it fails and the caller falls back to its JSON
/// source. `Ok(None)` means "no usable blob — use the fallback chain".
pub async fn load_deflated_rkyv_blob<P, T: 'static>(
    provider: &P,
    path: &str,
    resource: &str,
    view_of: impl Fn(&[u8]) -> Result<&'static T, BlobLoadRejection>,
) -> Result<Option<&'static T>, OrigaError>
where
    P: origa::traits::CdnProvider,
{
    let blob = match provider.fetch_bytes(path).await {
        Ok(blob) => blob,
        Err(e) => {
            tracing::warn!("📖 {resource} blob unavailable ({e:?}), using fallback chain");
            return Ok(None);
        },
    };

    let view = match view_of(&blob) {
        Ok(view) => Some(view),
        Err(BlobLoadRejection::StaleGeneration) => {
            tracing::warn!(
                "📖 {resource} blob of a stale generation, purging cache entry and refetching"
            );
            purge_stale_blob_entry(path).await;
            match provider.fetch_bytes(path).await {
                Ok(refetched) => match view_of(&refetched) {
                    Ok(view) => Some(view),
                    Err(rejection) => {
                        tracing::warn!(
                            "📖 {resource} blob rejected after refetch ({rejection:?}), using fallback chain"
                        );
                        None
                    },
                },
                Err(e) => {
                    tracing::warn!(
                        "📖 {resource} blob refetch unavailable ({e:?}), using fallback chain"
                    );
                    None
                },
            }
        },
        Err(rejection) => {
            let reason = match rejection {
                BlobLoadRejection::Rejected(reason) => reason,
                BlobLoadRejection::StaleGeneration => "stale generation".to_string(),
            };
            tracing::warn!("📖 {resource} blob rejected ({reason}), using fallback chain");
            None
        },
    };

    if view.is_some() {
        tracing::debug!("📖 {resource} blob consumed, zero-copy");
    }
    Ok(view)
}
/// Injectable orchestration of [`fetch_text_verified`]: cache-first text
/// from any [`CdnProvider`], freshness verified against `manifest_hash`,
/// fresh refetch delegated to the `refetch` closure (the real one
/// overwrites the cache entry; tests inject a stub — the production bypass
/// needs the browser Cache API and cannot run in native tests).
///
/// Fail-open contract: a refetch failure keeps the already-fetched (stale)
/// body. That is exactly what callers got before this heal existed — an
/// unreachable network must degrade to a working stale resource, not
/// convert it into a loader error. The divergence persists and the next
/// start re-attempts the heal. A refetched body that STILL diverges is
/// served too (best available) and logged — an edge/origin persistently
/// serving divergent content stays visible in the logs instead of
/// silently looping detect→refetch on every start.
///
/// `Unverified` (no manifest hash — native build, offline start, untracked
/// path) intentionally trusts the cache. This is the opposite verdict of
/// the blob-guard family (`GuardExpectation::Mismatch` for a missing
/// path) and cannot be unified: an rkyv blob carries its guard in the
/// header, so an untracked path IS detectably anomalous; a plain text body
/// has nothing to compare against a manifest entry that does not exist —
/// trusting the cache is the only coherent option.
///
/// The hash cost is one sha256 pass over the body per call. Dictionary
/// loaders run once per app start (OnceLock guards), so even the largest
/// current consumer (grammar_v3.json, ~10 MB) pays a one-off start-up
/// cost. rkyv blobs stay out of this path — they carry their own
/// manifest_guard header and are verified without a text hash pass.
pub(crate) async fn resolve_verified_text<P, F, Fut>(
    cdn: &P,
    path: &str,
    manifest_hash: Option<&str>,
    refetch: F,
) -> Result<String, OrigaError>
where
    P: CdnProvider,
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<String, OrigaError>>,
{
    let text = cdn.fetch_text(path).await?;
    match text_freshness(&text, manifest_hash) {
        TextFreshness::Verified | TextFreshness::Unverified => Ok(text),
        TextFreshness::Stale => match refetch().await {
            Ok(fresh) => {
                if text_freshness(&fresh, manifest_hash) == TextFreshness::Stale {
                    tracing::warn!(
                        path = %path,
                        "Refetched body still diverges from manifest — serving it anyway"
                    );
                }
                Ok(fresh)
            },
            Err(e) => {
                tracing::warn!(
                    path = %path,
                    error = ?e,
                    "Cached body diverges from manifest and refetch failed — keeping the stale body"
                );
                Ok(text)
            },
        },
    }
}
/// Derive the Blob MIME type from the CDN path extension. Hardcoding
/// `audio/opus` couples decoding to a CDN filename convention; if a non-opus
/// record ever lands on the CDN the decoder would break silently. Falling back
/// to `audio/opus` matches the current CDN content while keeping other formats
/// decodeable if they appear.
pub(crate) fn mime_type_for_path(path: &str) -> &'static str {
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
