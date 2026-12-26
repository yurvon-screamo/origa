pub mod analytics;
pub mod analytics_identity;
#[cfg(all(target_arch = "wasm32", test))]
mod analytics_identity_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
mod analytics_wasm_tests;
pub mod capabilities;
pub mod config;
pub mod device_ai;
pub mod file_picker;
pub mod haptics;
#[cfg(all(target_arch = "wasm32", test))]
pub(crate) mod log_capture;
pub mod platform;
pub mod review_request;
#[cfg(all(target_arch = "wasm32", test))]
mod review_request_wasm_tests;
pub mod selftest;
pub mod share_intake;
pub mod shortcut_links;
pub mod tauri;
#[cfg(all(target_arch = "wasm32", test))]
pub(crate) mod tauri_mock;
pub mod updater;
pub mod version;
