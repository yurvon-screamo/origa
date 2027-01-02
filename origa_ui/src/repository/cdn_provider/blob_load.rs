//! Deflated-rkyv blob fast path: load, guard and parse, with the
//! rejection reasons a caller needs to purge and refetch.

use origa::domain::OrigaError;

use super::cache::{open_cache, save_response_to_cache};
use super::provider::{fetch_text_from_cdn, purge_stale_blob_entry};
use super::unreachable::{cdn_unreachable_error, is_cdn_unreachable};

/// Why a deflated-rkyv blob could not serve the fast path (uwuwu #1484).
#[derive(Debug)]
pub enum BlobLoadRejection {
    /// The cached blob belongs to an older format generation, or its bytes
    /// do not inflate at all (the pre-#1484 wire format was raw; poisoned
    /// bodies are indistinguishable from it) — the entry heals by purge +
    /// refetch.
    StaleGeneration,
    /// Guard mismatch or payload failure — the JSON fallback serves the
    /// load instead; a purge would not change what the CDN serves.
    Rejected(String),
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
