//! Cache-first CDN provider (ADR-053): serves from the Cache API
//! when present, refuses instantly when the CDN was proven
//! unreachable this run, and carries the blob/verified fetch paths.
//!
//! Modules by job: unreachable (verdict flag + policy), cache (Cache
//! API store), provider (the CdnProvider impl and free operations),
//! blob_load (deflated rkyv fast path), verified_fetch (manifest-
//! verified text). Public paths stay at `cdn_provider::` here.

mod blob_load;
mod cache;
mod provider;
mod unreachable;
mod verified_fetch;

pub use blob_load::{BlobLoadRejection, fetch_text_bypassing_cache, load_deflated_rkyv_blob};
pub(crate) use provider::CacheFirstCdnProvider;
#[cfg(test)]
pub(crate) use provider::get_cached_blob_url;
pub use provider::{
    cdn, delete_from_cache, is_cached, prefetch_blob_url, prefetch_to_cache, purge_entry,
    resolve_audio_url, store_text_in_cache,
};
#[cfg(any(target_arch = "wasm32", test))]
pub use unreachable::mark_cdn_unreachable;
pub use unreachable::{CdnUnreachableError, clear_cdn_unreachable, is_cdn_unreachable};
#[cfg(test)]
pub(crate) use unreachable::{FetchDecision, fetch_decision};
pub use verified_fetch::fetch_text_verified;
#[cfg(test)]
pub(crate) use verified_fetch::{TextFreshness, text_freshness};

#[cfg(target_arch = "wasm32")]
pub(crate) use cache::cdn_cache_url;
pub(crate) use cache::store_cache_marker;

pub const CDN_CACHE_NAME: &str = "origa-cdn-v1";

#[cfg(target_arch = "wasm32")]
#[path = "cdn_offline_wasm_tests.rs"]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod cdn_offline_wasm_tests;

#[cfg(test)]
mod tests;
