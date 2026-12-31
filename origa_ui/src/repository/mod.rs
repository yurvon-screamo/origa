pub mod api_response;
pub mod cache_manager;
pub mod cdn_provider;
mod dictionary_cache;
mod file_repository;
#[cfg(all(test, target_arch = "wasm32"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod file_repository_wasm_tests;
mod hybrid_repository;
#[cfg(all(test, target_arch = "wasm32"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod idb_sync_wasm_tests;
mod knowledge_set_codec;
pub(crate) mod legacy_migration;
pub mod lesson_content;
pub mod login_failure;
pub(crate) mod session;
mod sync_meta_store;
pub(crate) mod sync_retry;
pub mod trailbase_auth;
pub mod trailbase_client;
pub(crate) mod trailbase_id;
mod trailbase_records;
mod trailbase_repository;
pub mod trailbase_session;
mod wire_fingerprint;

pub use cdn_provider::cdn as cdn_provider;

pub use dictionary_cache::{
    DICTIONARY_FILE_NAMES, cleanup_legacy_dictionary_cache, get_cached_dictionary_files,
    get_cached_vocabulary_rkyv, save_dictionary_file_to_cache, save_vocabulary_to_cache_rkyv,
};
pub use hybrid_repository::HybridUserRepository;
pub use login_failure::{
    LoginFailure, OAuthFailure, classify_login_failure, classify_plugin_error,
    oauth_failure_message,
};
pub use session::{
    clear_session_async, get_last_sync_time, get_session, get_session_async,
    migrate_session_to_store_if_needed, set_last_sync_time, set_pkce_verifier_async,
    set_session_async, take_pkce_verifier_async,
};
pub use trailbase_client::{AuthError, OAuthProvider, TrailBaseClient};
pub(crate) use trailbase_id::{redact as redact_id, uuid_to_ulid};
