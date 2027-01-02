//! Manifest-verified text fetch: freshness classification against
//! the client manifest hash, with the verified-fetch fallback.

use super::blob_load::fetch_text_bypassing_cache;
use super::provider::cdn;
use origa::domain::OrigaError;
use origa::traits::CdnProvider;

/// Verdict of comparing a cache-served text body against the manifest
/// hash of its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFreshness {
    /// Body hash equals the manifest hash — the cache is current.
    Verified,
    /// The manifest tracks the file and the hash differs — stale body.
    Stale,
    /// No manifest hash available (native build, offline start, untracked
    /// path) — unverifiable, the cache is trusted at the usual level.
    Unverified,
}

/// Pure decision core of [`fetch_text_verified`]: sha256-hex of the body
/// vs the manifest hash (lowercase hex, as the deploy manifest stores it).
/// The comparison is ASCII-case-insensitive so a future producer emitting
/// uppercase hex cannot turn every fetch into a perpetual divergence.
pub fn text_freshness(text: &str, manifest_hash: Option<&str>) -> TextFreshness {
    let Some(expected) = manifest_hash else {
        return TextFreshness::Unverified;
    };
    let actual: String = origa::dictionary::cdn_blob::sha256_bytes(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if actual.eq_ignore_ascii_case(expected) {
        TextFreshness::Verified
    } else {
        TextFreshness::Stale
    }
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
pub(super) async fn resolve_verified_text<P, F, Fut>(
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

/// Cache-first text fetch with manifest verification. A cache hit whose
/// body hash diverges from the remote manifest is refetched over the
/// network, overwriting the cache entry (via [`fetch_text_bypassing_cache`]).
///
/// The divergence is reachable for installs whose cache predates the
/// file's manifest tracking: the manifest diff cannot invalidate those
/// (cache_manager::find_stale_entries walks local entries only, and the
/// first post-deploy run already synced the local manifest). Without the
/// check a body edited on the CDN would serve stale forever — the stale
/// counter readings bug (uwuwu origa mJvjEgSqp0).
pub async fn fetch_text_verified(path: &str) -> Result<String, OrigaError> {
    let manifest_hash = crate::repository::cache_manager::remote_hash_for(path);
    resolve_verified_text(cdn(), path, manifest_hash, || {
        fetch_text_bypassing_cache(path)
    })
    .await
}
