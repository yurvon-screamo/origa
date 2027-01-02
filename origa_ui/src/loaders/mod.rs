pub mod card_precache_loader;
pub mod card_precache_queue;
pub mod data_loader;
pub mod dictionary;
mod dictionary_verified_fetch_wasm_tests;
pub mod example_loader;
pub mod furigana_dict_loader;
pub mod grammar_precompute_loader;
pub mod jlpt_content_loader;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod kanji_art_heal_wasm_tests;
pub mod kanji_art_manifest;
pub mod kanji_bundle_store;
pub mod loading_message;
pub mod model_cache;
pub mod ocr_model_loader;
pub mod phrase_data_loader;
pub mod phrase_loader;
pub mod pitch_audio_loader;
pub mod precache_loader;
pub mod step_content_loader;
// The browser-only recovery task; on the host build only its tests exist.
#[cfg(any(target_arch = "wasm32", test))]
pub mod recovery;
pub mod startup_user_writers;
pub mod well_known_set_loader;
#[cfg(target_arch = "wasm32")]
pub mod whisper_model_loader;
pub mod word_creation;
pub mod word_identity_scan;

pub use ocr_model_loader::ModelLoader;
pub use origa::domain::loaded_step_content;
pub use origa::domain::step_content_or_default as get_step_content;
pub use step_content_loader::load_step_content;
pub use well_known_set_loader::WellKnownSetLoaderImpl;
