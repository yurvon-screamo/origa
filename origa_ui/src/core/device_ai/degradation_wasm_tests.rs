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
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;

use super::{Feature, available, reset_cached_capabilities};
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

#[wasm_bindgen_test]
async fn caps_failure_on_android_escalates_to_error_event() {
    let _serial = super::test_serial_lock().lock().await;
    log_capture::install();
    reset_cached_capabilities();
    // The log buffer is process-global: drain once right before driving the
    // behaviour under test so earlier suites' events stay out of the verdict.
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

    // False is the expected routing outcome (fallback), the assertion below
    // is about the observability level accompanying it.
    let routed = available(Feature::TextRecognition).await;
    assert!(!routed, "failed caps query must route to fallback");

    // Count by THIS test's rejection marker, not by the generic phrase:
    // the shared log buffer accumulates caps-failure events from the other
    // device_ai tests (availability checks, real-invoke probes) that do not
    // drain it, so the generic phrase under-counts by pollution.
    let all = log_capture::take_events();
    let caps_events: Vec<_> = all
        .iter()
        .filter(|(_, message)| message.contains("[PLUGIN_FAILURE]"))
        .cloned()
        .collect();
    assert_eq!(
        caps_events.len(),
        1,
        "exactly one caps-failure event expected, all events: {all:?}"
    );
    assert_eq!(
        caps_events[0].0,
        Level::ERROR,
        "on android a caps failure must be an error (Sentry event), got: {:?}",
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
    // Desktop UA is pinned explicitly: relying on the runner's UA made this
    // test depend on the CI browser and on other suites' UA overrides. Since
    // uwuwu#1098 plugin-less platforms skip the query before any invoke: no
    // caps failure to grade, only "no plugin round-trip, no error event".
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

    // uwuwu#1757: the leaked selftest pull-poll invokes a foreign command
    // through this same process-global bridge during this test's window on CI.
    // Inject one deterministically: a non-plugin command must resolve cleanly,
    // never be rejected as an `[UNEXPECTED]` plugin round-trip. A mock reverted
    // to reject-all would fail this pin without relying on the flaky local
    // interleaving.
    let foreign = crate::core::tauri::invoke_promise("get_current_deep_link", &JsValue::UNDEFINED)
        .expect("foreign bridge call starts");
    assert!(
        JsFuture::from(foreign).await.is_ok(),
        "foreign IPC must not be rejected as a plugin round-trip"
    );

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
