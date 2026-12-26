//! WASM tests for the capabilities-failure Sentry escalation gate.
//!
//! The gate (task 20261104051142-inn7qka): a capabilities query failure on
//! a platform that expects the native path (android/ios/macos) must surface
//! as an `error!` event (Sentry-visible), while on plugin-less platforms it
//! stays `warn!` (a breadcrumb — fallback routing is the normal path there).
//! A quiet downgrade back to a single `warn!` would restore the original
//! invisibility bug, so the event level itself is the assertion target.

#![cfg(all(target_arch = "wasm32", test))]

use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;

use super::{Feature, available, reset_cached_capabilities};
use crate::core::capabilities::CaptureCapabilities;
use crate::core::log_capture;
use crate::core::tauri_mock::{TauriMock, UserAgentOverride, all_available_caps, rejected_with};
use tracing::Level;

wasm_bindgen_test_configure!(run_in_browser);

/// Android WebView user agent — the platform gate matches "android" from
/// the UA before the Tauri check.
const ANDROID_UA: &str = "Mozilla/5.0 (Linux; Android 15; Pixel 6) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36";
/// Desktop browser UA: with the Tauri mock installed the platform resolves to
/// `linux`, a plugin-less platform. Pinning it removes the runner-UA and
/// cross-test UA-override assumptions from the web-skip contract.
const DESKTOP_LINUX_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

fn events_about(marker: &str) -> Vec<(Level, String)> {
    log_capture::take_events()
        .into_iter()
        .filter(|(_, message)| message.contains(marker))
        .collect()
}

/// The gate: a capabilities query failure on a platform that expects the
/// native path surfaces as exactly one `error!` event per start, carrying
/// the rejection text. A quiet downgrade back to `warn!`-only would restore
/// the original invisibility bug, so the event level itself is asserted.
#[wasm_bindgen_test]
async fn caps_failure_on_android_escalates_to_error_event() {
    let _serial = super::test_serial_lock().lock().await;
    log_capture::install();
    reset_cached_capabilities();
    // Drain once right before driving the behaviour: the log buffer is
    // process-global and earlier suites leave their events in it.
    log_capture::take_events();
    let _ua = UserAgentOverride::install(ANDROID_UA);
    // Reject the caps query — the plugin "present but failing" scenario.
    let _mock = TauriMock::install(|command, _args| {
        let command = command.as_string().unwrap_or_default();
        if command.ends_with("get_capabilities") {
            rejected_with("[PLUGIN_FAILURE]", "caps query failed")
        } else {
            rejected_with("[UNEXPECTED]", &command)
        }
    });

    // False is the expected routing outcome (fallback); the assertion is
    // about the one Sentry-visible event that names the failure.
    let caps = CaptureCapabilities::detect().await;
    assert!(!caps.native_ocr, "failed caps query must route to fallback");

    // Count the ERROR events only: the per-query refusal is a console
    // line (warn), the event is the one `detect` writes.
    let caps_events: Vec<_> = log_capture::take_events()
        .into_iter()
        .filter(|(level, message)| *level == Level::ERROR && message.contains("[PLUGIN_FAILURE]"))
        .collect();
    assert_eq!(
        caps_events.len(),
        1,
        "exactly one caps-failure event expected, got: {caps_events:?}"
    );
    assert_eq!(
        caps_events[0].0,
        Level::ERROR,
        "on android a caps failure must be an error (Sentry event), got: {:?}",
        caps_events[0]
    );
    assert!(
        caps_events[0].1.contains("reason=query_failed:"),
        "the event must name the reason, got: {:?}",
        caps_events[0]
    );
}

#[wasm_bindgen_test]
async fn web_platform_skips_the_query_without_a_round_trip() {
    let _serial = super::test_serial_lock().lock().await;
    log_capture::install();
    reset_cached_capabilities();
    // Drain once before driving the behaviour: the log buffer is global and
    // earlier suites may have left events in it. No timer wait — a leaked
    // background poll invokes only foreign commands, which the mock below
    // answers without emitting a graded event (uwuwu#1757).
    log_capture::take_events();
    // uwuwu#1757: on CI the preceding `three_concurrent…` test panicked under
    // panic=abort — the JS trap shim kept the instance alive without unwinding,
    // so that test's Android-UA guard was never dropped and this test inherited
    // `android` in Navigator.prototype. Model that leaked guard here: both
    // overrides are RAII, so the genuine descriptor is restored on drop and the
    // model does not outlive this test. With the platform forced to `android`
    // the own `available()` call would invoke the plugin and emit the exact CI
    // signature — the Desktop pin below is what actually prevents the cascade.
    let _leaked_android_ua = UserAgentOverride::install(ANDROID_UA);
    let _ua = UserAgentOverride::install(DESKTOP_LINUX_UA);
    let _mock = TauriMock::install(|command, _args| {
        let command = command.as_string().unwrap_or_default();
        if command.starts_with("plugin:device-ai-apis|") {
            rejected_with("[UNEXPECTED]", &command)
        } else {
            // Unrelated IPC (e.g. a leaked selftest pull-poll) is not a
            // plugin round-trip and must not produce an `[UNEXPECTED]` event.
            JsValue::UNDEFINED
        }
    });

    let routed = available(Feature::TextRecognition).await;
    assert!(!routed, "plugin-less platforms route to the fallback");

    let all = log_capture::take_events();
    assert!(
        all.iter()
            .all(|(_, message)| !message.contains("[UNEXPECTED]")),
        "the plugin must not be invoked on web at all — no round-trip, \
         got events: {all:?}"
    );
    assert!(
        all.iter()
            .any(|(_, message)| message.contains("no plugin backend")),
        "the skip must leave a debug breadcrumb, got events: {all:?}"
    );
    assert!(
        all.iter().all(|(level, _)| *level != Level::ERROR),
        "a plugin-less skip must never escalate to error (Sentry), got: {all:?}"
    );
}

#[wasm_bindgen_test]
async fn cached_caps_skip_the_query_and_its_event() {
    let _serial = super::test_serial_lock().lock().await;
    log_capture::install();
    reset_cached_capabilities();
    let _ua = UserAgentOverride::install(ANDROID_UA);
    let _mock = TauriMock::install(|command, _args| {
        let command = command.as_string().unwrap_or_default();
        if command.ends_with("get_capabilities") {
            all_available_caps()
        } else {
            rejected_with("[UNEXPECTED]", &command)
        }
    });

    assert!(
        available(Feature::TextRecognition).await,
        "available caps must route native"
    );
    log_capture::take_events();

    // Second call hits the cache: no repeated caps event noise.
    assert!(available(Feature::TextRecognition).await);
    let caps_events = events_about("capabilities query");
    assert!(
        caps_events.is_empty(),
        "cached capabilities must not re-emit caps events, got: {caps_events:?}"
    );
}

/// iPhone UA (the real one carries `CPU iPhone OS 18_7 like Mac OS X`):
/// `platform_name()` resolves `ios`, a platform that expects native AI.
const IPHONE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) \
     AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.7 Mobile/15E148 Safari/604.1";
const DEGRADATION_MARKER: &str = "capture capability unavailable";

/// Capabilities payload with every feature reported unavailable — an
/// honest `available = false` answer from the plugin.
fn all_unavailable_caps() -> JsValue {
    let status = || {
        let s = js_sys::Object::new();
        js_sys::Reflect::set(&s, &JsValue::from_str("available"), &JsValue::FALSE)
            .expect("set available");
        JsValue::from(s)
    };
    let caps = js_sys::Object::new();
    for key in ["speechRecognition", "speechSynthesis", "textRecognition"] {
        js_sys::Reflect::set(&caps, &JsValue::from_str(key), &status()).expect("set feature");
    }
    caps.into()
}

/// Capabilities payload with speech available and OCR reported
/// unavailable — a single false feature.
fn speech_available_ocr_unavailable_caps() -> JsValue {
    let status = |available| {
        let s = js_sys::Object::new();
        let value = if available {
            JsValue::TRUE
        } else {
            JsValue::FALSE
        };
        js_sys::Reflect::set(&s, &JsValue::from_str("available"), &value).expect("set available");
        JsValue::from(s)
    };
    let caps = js_sys::Object::new();
    for (key, available) in [
        ("speechRecognition", true),
        ("speechSynthesis", false),
        ("textRecognition", false),
    ] {
        js_sys::Reflect::set(&caps, &JsValue::from_str(key), &status(available))
            .expect("set feature");
    }
    caps.into()
}

/// Runs `CaptureCapabilities::detect` on an iPhone UA and returns the
/// degradation events it emitted. The caller installs the bridge double
/// before the call (a `TauriMock` or nothing for the no-bridge case).
async fn detect_events_on_iphone() -> Vec<(Level, String)> {
    let _serial = super::test_serial_lock().lock().await;
    log_capture::install();
    reset_cached_capabilities();
    log_capture::take_events();
    super::invoke::reset_in_flight_query();
    let _ua = UserAgentOverride::install(IPHONE_UA);
    let caps = CaptureCapabilities::detect().await;
    assert!(caps.platform == "ios", "the UA must resolve to ios");
    events_about(DEGRADATION_MARKER)
}

/// uwuwu#3088: an honest `available = false` answer is one start-time
/// event that carries the reason and an excerpt of the plugin's answer.
#[wasm_bindgen_test]
async fn detect_reports_one_event_with_reported_false_reason() {
    let _mock = TauriMock::install(|command, _args| {
        let command = command.as_string().unwrap_or_default();
        if command.ends_with("get_capabilities") {
            all_unavailable_caps()
        } else {
            rejected_with("[UNEXPECTED]", &command)
        }
    });
    let events = detect_events_on_iphone().await;

    assert_eq!(events.len(), 1, "one event per start, got: {events:?}");
    assert_eq!(events[0].0, Level::ERROR, "got: {:?}", events[0]);
    let message = &events[0].1;
    assert!(
        message.contains("reason=reported:false(speechRecognition,textRecognition)"),
        "got: {message}"
    );
    assert!(
        message.contains("speechRecognition") && message.contains("textRecognition"),
        "the excerpt of the plugin answer must name the keys, got: {message}"
    );
}

/// uwuwu#3088 (review Low): when only OCR is reported unavailable,
/// the label names only that key, not both features.
#[wasm_bindgen_test]
async fn detect_reports_only_the_false_key_in_reported_reason() {
    let _mock = TauriMock::install(|command, _args| {
        let command = command.as_string().unwrap_or_default();
        if command.ends_with("get_capabilities") {
            speech_available_ocr_unavailable_caps()
        } else {
            rejected_with("[UNEXPECTED]", &command)
        }
    });
    let events = detect_events_on_iphone().await;

    assert_eq!(events.len(), 1, "one event per start, got: {events:?}");
    let message = &events[0].1;
    assert!(
        message.contains("reason=reported:false(textRecognition)"),
        "got: {message}"
    );
    assert!(
        !message.contains("reported:false(speechRecognition"),
        "the available feature must not be labelled false, got: {message}"
    );
    assert!(
        message.contains("features=native_ocr"),
        "only OCR is unavailable, got: {message}"
    );
}

/// uwuwu#3088: a rejected query is one start-time event that carries the
/// rejection text; the per-query «native path degraded» error is gone.
#[wasm_bindgen_test]
async fn detect_reports_one_event_with_query_failed_reason() {
    let _mock = TauriMock::install(|command, _args| {
        let command = command.as_string().unwrap_or_default();
        if command.ends_with("get_capabilities") {
            rejected_with("ACL_DENIED", "command not allowed")
        } else {
            rejected_with("[UNEXPECTED]", &command)
        }
    });
    let events = detect_events_on_iphone().await;

    assert_eq!(events.len(), 1, "one event per start, got: {events:?}");
    assert_eq!(events[0].0, Level::ERROR, "got: {:?}", events[0]);
    let message = &events[0].1;
    assert!(
        message.contains("reason=query_failed:")
            && message.contains("[ACL_DENIED] command not allowed"),
        "got: {message}"
    );
    assert!(
        !message.contains("native path degraded"),
        "the per-query error must not double the degradation, got: {message}"
    );
}

/// uwuwu#3088: with no Tauri bridge the event names `not_tauri` as the
/// reason instead of leaving three causeless errors.
#[wasm_bindgen_test]
async fn detect_reports_one_event_with_not_tauri_reason() {
    // A failed predecessor leaves its bridge double on `window` (the trap
    // shim does not unwind guards): start from the no-bridge state.
    let window = web_sys::window().expect("test browser window");
    let _ = js_sys::Reflect::delete_property(&window, &JsValue::from_str("__TAURI__"));
    let events = detect_events_on_iphone().await;

    assert_eq!(events.len(), 1, "one event per start, got: {events:?}");
    assert_eq!(events[0].0, Level::ERROR, "got: {:?}", events[0]);
    assert!(
        events[0].1.contains("reason=not_tauri"),
        "got: {:?}",
        events[0].1
    );
}
