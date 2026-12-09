/**
 * Cache API contract of the app. The names below come from
 * `origa_ui/src/repository/cdn_provider.rs` and
 * `origa_ui/src/store/offline_bundle_store.rs`; steps that reset or wait
 * on the same markers share one literal source so a rename in the app
 * only needs one change here.
 */

/** Cache store owned by the dictionary / CDN layer. */
export const CDN_CACHE_NAME = "origa-cdn-v1";

/** Written after a finished card pre-cache run (`card_precache_loader.rs`). */
export const PRECACHE_MARKER = "/__origa_card_cache_complete__";

/** Card-cache state in localStorage, stored as JSON by gloo-storage. */
export const CARD_CACHE_STATE_KEY = "__origa_card_cache_state__";
