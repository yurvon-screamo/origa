//! Sentry integration for the WASM frontend.
//!
//! Sentry's JavaScript SDK is used (the Rust `sentry` crate does not compile
//! to WASM). The loader script is injected dynamically at runtime via the DOM
//! (`<script src="https://js.sentry-cdn.com/{public_key}.min.js">`) rather than
//! hardcoded in `index.html`, so the DSN can be parameterised at build time
//! through `SENTRY_DSN_UI` without violating the Cargo "build scripts must not
//! mutate committed source files" contract. See ADR-036 §4.
//!
//! The `layer = "ui"` scope tag distinguishes WASM/browser events from
//! tauri-native events in the shared Sentry project.
//!
//! ## Panic bridge
//!
//! `init()` does not install the panic hook itself — `lib.rs::init_tracing`
//! wraps the existing `console_error_panic_hook` so that Rust panics are first
//! forwarded to `capture_exception` and then logged to the browser console.
//! On the WASM side there is no `flush(None)` concern: the JS SDK flushes
//! asynchronously, so the panic hook never blocks.
//!
//! Modules by job: init (bootstrap + loader injection), inject (script tag),
//! queue (capture + pre-load queue), fingerprint (event class grouping).

mod fingerprint;
mod init;
mod inject;
mod queue;

pub use init::{dsn_ui, init};
pub use queue::{capture_exception, capture_message};

#[cfg(test)]
mod tests;
#[cfg(all(target_arch = "wasm32", test))]
mod wasm_tests;
