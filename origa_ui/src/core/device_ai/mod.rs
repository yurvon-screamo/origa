//! High-level device-ai provider: capabilities-first routing decisions plus
//! cached access to the plugin's native ASR/OCR.
//!
//! Routing contract:
//! - Web (no Tauri) → the plugin is unreachable; [`available`] returns `false`
//!   for every feature and callers use the WASM fallback.
//! - Tauri on Windows/Linux → the plugin is not compiled in; the capabilities
//!   query is skipped entirely (uwuwu#1098) — no invoke, no ACL rejection,
//!   capabilities collapse to unavailable, fallback is used.
//! - Tauri on macOS/iOS/Android → capabilities are queried once, cached, and
//!   each feature routes to device-ai when reported available, otherwise to
//!   the fallback stack.
//!
//! All plugin access goes through [`invoke`], which enforces a per-call
//! timeout so a hung native call falls back instead of freezing the UI.

pub mod contracts;

#[cfg(all(target_arch = "wasm32", test))]
pub(crate) fn test_serial_lock() -> &'static futures::lock::Mutex<()> {
    static LOCK: std::sync::OnceLock<futures::lock::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| futures::lock::Mutex::new(()))
}

#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod degradation_wasm_tests;
mod invoke;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod invoke_wasm_tests;

use std::cell::RefCell;

#[cfg(target_arch = "wasm32")]
use contracts::RecognitionResult;
use contracts::{Capabilities, TextRecognitionResult};

use leptos::wasm_bindgen::JsValue;

use crate::core::tauri;

/// Feature identifiers used by routing decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    SpeechRecognition,
    TextRecognition,
}

impl Feature {
    fn status(self, caps: &Capabilities) -> bool {
        match self {
            Self::SpeechRecognition => caps.speech_recognition.available,
            Self::TextRecognition => caps.text_recognition.available,
        }
    }
}

/// How the last capabilities resolution ended — the `reason=` of the
/// start-time degradation event (uwuwu#3088: the event named the feature
/// but not the cause, so an iOS regression could not be told apart from
/// a missing bridge or a rejected query).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// No Tauri shell: the plugin was never asked.
    NotTauri,
    /// The query was rejected or timed out; carries the rejection text.
    QueryFailed(String),
    /// The plugin answered; `raw_excerpt` is the start of its answer.
    Reported {
        speech: bool,
        ocr: bool,
        raw_excerpt: String,
    },
}

/// Longest plugin-answer excerpt kept in the resolution.
const RAW_EXCERPT_CHARS: usize = 300;

thread_local! {
    /// Capabilities cache. `None` = not yet queried; `Some(caps)` = queried
    /// (possibly all-unavailable). Queried once per session to avoid repeated
    /// plugin round-trips on every OCR/ASR call.
    static CACHED_CAPABILITIES: RefCell<Option<Capabilities>> = const { RefCell::new(None) };
}

thread_local! {
    /// Outcome of the last capabilities resolution. `None` until a
    /// resolution recorded one; read once per start by `detect`.
    static LAST_RESOLUTION: RefCell<Option<Resolution>> = const { RefCell::new(None) };
}

fn record_resolution(resolution: Resolution) {
    LAST_RESOLUTION.with(|slot| *slot.borrow_mut() = Some(resolution));
}

/// The outcome of the last capabilities resolution, if any was recorded.
pub fn last_resolution() -> Option<Resolution> {
    LAST_RESOLUTION.with(|slot| slot.borrow().clone())
}

/// First [`RAW_EXCERPT_CHARS`] characters of the plugin's answer as JSON
/// (or its debug form when it is not JSON-serialisable).
pub(super) fn raw_excerpt(raw: &JsValue) -> String {
    let text = js_sys::JSON::stringify(raw)
        .map(|json| json.as_string().unwrap_or_default())
        .unwrap_or_else(|_| format!("{raw:?}"));
    text.chars().take(RAW_EXCERPT_CHARS).collect()
}

/// Test hook: clears the capabilities cache so each test starts clean and
/// stays order-independent.
#[cfg(all(target_arch = "wasm32", test))]
pub(crate) fn reset_cached_capabilities() {
    CACHED_CAPABILITIES.with(|c| *c.borrow_mut() = None);
    LAST_RESOLUTION.with(|slot| *slot.borrow_mut() = None);
}

/// Returns `true` if the device-ai plugin could be present at all.
///
/// Cheap, synchronous, allocation-free — the first check before any async
/// plugin round-trip. This is a runtime check, not a compile-time `cfg`:
/// the frontend is one WASM binary shared across every Tauri host, so
/// `target_os` is always `unknown` here. The actual per-platform presence
/// (plugin registered on macOS/iOS/Android, absent on Windows/Linux) is
/// resolved by the capabilities query — an unregistered plugin rejects the
/// `get_capabilities` invoke and collapses to "unavailable".
pub fn plugin_compiled_in() -> bool {
    tauri::is_tauri()
}

/// Reports whether `feature` is available via device-ai on this platform.
///
/// On plugin-less platforms (web, Windows/Linux) no query happens at all
/// (uwuwu#1098): the call collapses to `false` before any invoke. On
/// plugin platforms a one-shot capabilities query runs on first use, then
/// reads the cache; any failure (invoke error, timeout) collapses to
/// "unavailable" so callers transparently use the fallback stack.
pub async fn available(feature: Feature) -> bool {
    if !plugin_compiled_in() {
        tracing::debug!("device-ai: {feature:?} unavailable — not running in a Tauri WebView");
        record_resolution(Resolution::NotTauri);
        return false;
    }
    let caps = match cached_or_query().await {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(
                "device-ai: {feature:?} — capabilities query failed ({e}), using fallback"
            );
            return false;
        },
    };
    let status = feature.status(&caps);
    tracing::debug!("device-ai: {feature:?} available = {status}");
    status
}

/// Pure routing predicate: does this platform have a device-ai plugin backend
/// that a capabilities query could reach at all? Windows/Linux/web have no
/// plugin by design (`expects_native_ai` is the canonical platform matrix) —
/// a query there is doomed and only produces ACL-reject noise (uwuwu#1098),
/// so [`cached_or_query`] collapses to all-unavailable without the
/// round-trip. Kept as a named function (not an inline call) so the routing
/// contract stays unit-testable without a webview.
fn capabilities_query_expected(platform: &str) -> bool {
    crate::core::capabilities::expects_native_ai(platform)
}

/// Resolves capabilities from the cache, querying the plugin on first access.
///
/// Concurrent first callers share one in-flight query (single-flight lives in
/// [`invoke::get_capabilities`]), so everyone receives the same real result —
/// nobody collapses to "unavailable" merely because a query is already
/// running. This matters because callers are one-shot (e.g. the live-recorder
/// mount effect): without sharing, the loser would never re-check (#570).
///
/// Only a *successful* query is cached — including an honest "all features
/// unavailable". A transient failure (plugin not yet ready, timeout, decode
/// error) is returned as `all_unavailable` for the current call but is NOT
/// cached, so the next call retries instead of permanently disabling device-ai
/// for the whole session.
async fn cached_or_query() -> Result<Capabilities, String> {
    if let Some(caps) = CACHED_CAPABILITIES.with(|c| c.borrow().clone()) {
        return Ok(caps);
    }

    // Platforms without the compiled-in plugin (Windows/Linux — uwuwu#1098)
    // never pass the ACL: querying them only produces the "Command … not
    // allowed by ACL" warn on every boot. Collapse to all-unavailable
    // without the doomed round-trip; the fallback routing below is their
    // normal path, not a degradation.
    let platform = crate::core::platform::platform_name();
    if !capabilities_query_expected(&platform) {
        tracing::debug!(
            "device-ai: no plugin backend on {platform} — capabilities unavailable, fallbacks only"
        );
        return Ok(Capabilities::all_unavailable());
    }

    match invoke::get_capabilities().await {
        Ok((caps, raw_excerpt)) => {
            CACHED_CAPABILITIES.with(|c| *c.borrow_mut() = Some(caps.clone()));
            record_resolution(Resolution::Reported {
                speech: caps.speech_recognition.available,
                ocr: caps.text_recognition.available,
                raw_excerpt,
            });
            tracing::info!(
                "device-ai: native capabilities — speech_recognition={}, text_recognition={}",
                caps.speech_recognition.available,
                caps.text_recognition.available,
            );
            Ok(caps)
        },
        Err(e) => {
            // Unreachable for plugin-less platforms (skipped above), so every
            // Err here is a capabilities failure on a platform that expects
            // the native path — a degradation. The Sentry event is the one
            // start-time event of `CaptureCapabilities::detect`, which reads
            // this outcome and names the reason (uwuwu#3088); here it stays a
            // console line, not a second event per query.
            tracing::warn!("device-ai: capabilities query failed ({e}), using fallback");
            record_resolution(Resolution::QueryFailed(e));
            Ok(Capabilities::all_unavailable())
        },
    }
}

/// Recognize text in a base64-encoded image via native OCR. Returns `Err` if
/// the plugin is unavailable or the call fails — callers fall back to WASM.
pub async fn recognize_text(base64: &str) -> Result<TextRecognitionResult, String> {
    invoke::recognize_text(base64).await
}

/// One-shot live-microphone recognition. Returns `Err` if unavailable —
/// callers fall back to recording + Whisper WASM.
///
/// WASM-only: the plugin's JS bridge.
#[cfg(target_arch = "wasm32")]
pub async fn recognize_live(language: &str) -> Result<RecognitionResult, String> {
    invoke::recognize_live(language).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_status_reads_available_flag() {
        let mut caps = Capabilities::all_unavailable();
        caps.speech_recognition.available = true;

        assert!(Feature::SpeechRecognition.status(&caps));
        assert!(!Feature::TextRecognition.status(&caps));
    }

    #[test]
    fn all_unavailable_reports_false_for_every_feature() {
        let caps = Capabilities::all_unavailable();

        assert!(!Feature::SpeechRecognition.status(&caps));
        assert!(!Feature::TextRecognition.status(&caps));
    }

    /// uwuwu#1098: the capabilities query is expected only on platforms with
    /// a plugin backend; on Windows/Linux the query is skipped entirely (no
    /// doomed ACL round-trip), on web there is no Tauri shell.
    #[test]
    fn capabilities_query_expected_only_on_plugin_platforms() {
        for platform in ["macos", "ios", "android"] {
            assert!(
                capabilities_query_expected(platform),
                "{platform} hosts the plugin backend — query expected"
            );
        }
        for platform in ["linux", "windows"] {
            assert!(
                !capabilities_query_expected(platform),
                "{platform} has no plugin backend — the query must be skipped"
            );
        }
        assert!(
            !capabilities_query_expected("webview-unknown"),
            "non-plugin platforms must skip the query"
        );
    }
}
