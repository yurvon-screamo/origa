//! Offline precache: base bundle download, phrase-bundle extraction,
//! and the legacy JSON cleanup that follows a successful pass.
//!
//! Submodules by responsibility: base_bundle (resource list, download,
//! marker), phrase_bundles (blob extraction into the Cache API),
//! legacy_cleanup (pre-blob keys removed after the pass).

mod base_bundle;
mod legacy_cleanup;
mod phrase_bundles;

pub use base_bundle::{
    DownloadResult, PreCacheProgress, is_bundle_downloaded, precache_base_bundle,
};
pub use phrase_bundles::extract_phrase_bundles_to_cache;

const PHRASE_BUNDLE_COUNT: usize = 6;

#[cfg(test)]
mod tests;
#[cfg(all(target_arch = "wasm32", test))]
mod wasm_tests;
