//! WASM tests for the `device-ai-apis` JS bridge contracts.
//!
//! Two contract groups live here:
//!
//! - `vision_recognize_text` payload: the plugin splits language selection by
//!   platform (iOS/macOS/Windows read `options.languages`, Android ML Kit
//!   reads `options.script` and silently defaults to the Latin recognizer
//!   when it is absent — which broke Japanese OCR on Android). These tests
//!   pin the payload so the cross-platform fields cannot regress.
//! - `get_capabilities` single-flight + cache (#570): concurrent first
//!   callers must share one query and all receive the real result — the old
//!   `CAPABILITIES_LOADING` shortcut handed the loser a synthetic
//!   "unavailable", and one-shot callers (live-recorder mount effect) never
//!   re-checked, permanently hiding the macOS record button.
//!
//! The single-flight/cache suite pins the platform to a plugin backend
//! (Android UA override) before driving `available()`: since uwuwu#1098
//! plugin-less platforms (web/Windows/Linux) skip the query before any
//! invoke, so the mechanics under test exist only on plugin platforms.
//!
//! Every test is order-independent: module state (capabilities cache,
//! in-flight query slot) and the fake `window.__TAURI__` bridge are reset at
//! the start and the end of each test, with a per-test invoke counter. The
//! bridge answers only the plugin command under test — unrelated IPC traffic
//! (a leaked selftest pull-poll, for instance) cannot enter a verdict window.

#![cfg(all(target_arch = "wasm32", test))]

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use wasm_bindgen_test::*;

use super::invoke::build_recognize_text_payload;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn recognize_text_payload_sets_japanese_script_for_android_ml_kit() {
    let payload = build_recognize_text_payload("aGVsbG8=");

    let options = js_sys::Reflect::get(&payload, &JsValue::from_str("options"))
        .expect("payload.options exists");

    let script = js_sys::Reflect::get(&options, &JsValue::from_str("script"))
        .expect("options.script exists");

    assert_eq!(script.as_string().as_deref(), Some("japanese"));
}

#[wasm_bindgen_test]
fn recognize_text_payload_keeps_vision_fields_for_apple_platforms() {
    let payload = build_recognize_text_payload("aGVsbG8=");

    let options = js_sys::Reflect::get(&payload, &JsValue::from_str("options"))
        .expect("payload.options exists");
    let languages = js_sys::Reflect::get(&options, &JsValue::from_str("languages"))
        .expect("options.languages exists");
    let languages = languages
        .dyn_into::<js_sys::Array>()
        .expect("options.languages is an array");
    assert_eq!(languages.length(), 1);
    assert_eq!(
        languages.at(0).as_string().as_deref(),
        Some("ja"),
        "Japanese BCP-47 tag for Vision recognitionLanguages"
    );

    let level = js_sys::Reflect::get(&options, &JsValue::from_str("recognitionLevel"))
        .expect("options.recognitionLevel exists");
    assert_eq!(level.as_string().as_deref(), Some("accurate"));

    let image =
        js_sys::Reflect::get(&payload, &JsValue::from_str("image")).expect("payload.image exists");
    let base64 =
        js_sys::Reflect::get(&image, &JsValue::from_str("base64")).expect("image.base64 exists");
    assert_eq!(base64.as_string().as_deref(), Some("aGVsbG8="));
}

// =============================================================================
// Capabilities: single-flight query + cache (#570)
// =============================================================================

use crate::core::device_ai::{self, Feature};
use crate::core::tauri_mock::UserAgentOverride;

/// Android WebView user agent — pins `platform_name()` to a plugin backend
/// (see the module docs on the uwuwu#1098 skip).
const ANDROID_UA: &str = "Mozilla/5.0 (Linux; Android 15; Pixel 6) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36";

/// How long a test waits for spawned tasks, in 10 ms ticks.
const COMPLETION_TICKS: u32 = 300;
/// The only command the test bridge answers and counts. A background poll
/// left running by another suite invokes `get_current_deep_link` through the
/// same process-global `window.__TAURI__`; answering it here with `null`
/// keeps it out of this suite's counters (uwuwu#1757).
const GET_CAPABILITIES: &str = "plugin:device-ai-apis|get_capabilities";

/// Resets every piece of module state a capabilities test can observe:
/// the cache, the in-flight query slot and any fake bridge from a previous
/// test. Called at the start and the end of each test so execution order
/// cannot couple them.
fn reset_module_state() {
    remove_fake_tauri();
    super::invoke::reset_in_flight_query();
    super::reset_cached_capabilities();
}

/// Installs `window.__TAURI__.core.invoke` with a script body that handles
/// only [`GET_CAPABILITIES`]. Other commands resolve with `null`: a leaked
/// background poll then cannot enter this suite's counters or verdicts.
fn install_invoke_fn(script_body: &str) {
    let window = web_sys::window().expect("test browser window");
    let body = format!(
        "if (String(command).indexOf('{GET_CAPABILITIES}') !== 0) {{ \
             return Promise.resolve(null); \
         }} \
         window.__fakeInvokeCount = (window.__fakeInvokeCount || 0) + 1; \
         {script_body}"
    );
    let invoke_fn = js_sys::Function::new_with_args("command, args", &body);

    let core = js_sys::Object::new();
    js_sys::Reflect::set(&core, &JsValue::from_str("invoke"), &invoke_fn.into())
        .expect("set core.invoke");
    let tauri = js_sys::Object::new();
    js_sys::Reflect::set(&tauri, &JsValue::from_str("core"), &core.into())
        .expect("set __TAURI__.core");

    js_sys::Reflect::set(
        &window,
        &JsValue::from_str("__fakeInvokeCount"),
        &JsValue::from_f64(0.0),
    )
    .expect("reset invoke counter");
    js_sys::Reflect::set(&window, &JsValue::from_str("__TAURI__"), &tauri.into())
        .expect("install fake __TAURI__");
}

/// Installs a capabilities bridge that resolves immediately with `payload`.
/// No wall-clock timer sits between a call and its verdict.
fn install_fake_tauri(payload: &JsValue) {
    let window = web_sys::window().expect("test browser window");
    js_sys::Reflect::set(&window, &JsValue::from_str("__fakeDeviceAiCaps"), payload)
        .expect("set fake payload");
    install_invoke_fn("return Promise.resolve(window.__fakeDeviceAiCaps);");
}

/// Installs a capabilities bridge whose promise resolves only when
/// [`settle_deferred_invoke`] runs. The concurrent-callers tests hold the
/// shared-query window open by control flow instead of by a timer.
fn install_deferred_fake_tauri() {
    install_invoke_fn(
        "return new Promise(function (resolve) { window.__fakeResolve = resolve; });",
    );
}

/// Releases the deferred promise installed by [`install_deferred_fake_tauri`].
fn settle_deferred_invoke(payload: &JsValue) {
    let window = web_sys::window().expect("test browser window");
    let resolve =
        js_sys::Reflect::get(&window, &JsValue::from_str("__fakeResolve")).expect("read resolve");
    let resolve: js_sys::Function = resolve.dyn_into().expect("deferred resolve is a function");
    let _ = resolve.call1(&JsValue::UNDEFINED, payload);
    let _ = js_sys::Reflect::delete_property(&window, &JsValue::from_str("__fakeResolve"));
}

/// Installs a bridge whose capabilities promise always rejects — models a
/// plugin/bridge failure so retry semantics can be pinned.
fn install_failing_tauri() {
    install_invoke_fn("return Promise.reject(new Error('fake bridge down'));");
}

/// Installs a bridge that throws synchronously for the capabilities command —
/// models a bridge that cannot even start the call (`invoke_promise` returns
/// `Err`), exercising the already-rejected-promise path of the shared slot.
fn install_throwing_tauri() {
    install_invoke_fn("throw new Error('sync bridge failure');");
}

/// Removes the fake bridge and its globals.
fn remove_fake_tauri() {
    let window = match web_sys::window() {
        Some(window) => window,
        None => return,
    };
    for key in [
        "__TAURI__",
        "__fakeDeviceAiCaps",
        "__fakeInvokeCount",
        "__fakeResolve",
    ] {
        let _ = js_sys::Reflect::delete_property(&window, &JsValue::from_str(key));
    }
}

/// Yields one microtask turn. Every `spawn_local` caller queued before this
/// await has then reached its first suspension point — where the shared query
/// slot is either joined or missed. No wall-clock delay is involved.
async fn yield_microtask() {
    JsFuture::from(js_sys::Promise::resolve(&JsValue::UNDEFINED))
        .await
        .expect("an already-resolved promise cannot reject");
}

/// Reads the fake invoke call counter installed by [`install_invoke_fn`].
fn invoke_count() -> f64 {
    let window = web_sys::window().expect("test browser window");
    js_sys::Reflect::get(&window, &JsValue::from_str("__fakeInvokeCount"))
        .expect("read invoke counter")
        .as_f64()
        .expect("invoke counter is a number")
}

/// uwuwu#1757: a leaked selftest pull-poll invokes `get_current_deep_link`
/// through the same process-global bridge. That traffic is not a plugin
/// query and must never enter this suite's counter.
#[wasm_bindgen_test]
async fn foreign_bridge_traffic_is_not_counted_as_a_plugin_query() {
    let _serial = super::test_serial_lock().lock().await;
    reset_module_state();
    let _ua = UserAgentOverride::install(ANDROID_UA);
    install_fake_tauri(&capabilities_payload(true));

    let foreign = crate::core::tauri::invoke_promise("get_current_deep_link", &JsValue::UNDEFINED)
        .expect("foreign bridge call starts");
    JsFuture::from(foreign)
        .await
        .expect("foreign bridge call resolves");

    assert_eq!(
        invoke_count(),
        0.0,
        "unrelated IPC must not enter the plugin query counter"
    );
    reset_module_state();
}

/// Builds the plugin's capabilities payload (camelCase wire format) with
/// speech recognition set to `speech_available`; every other feature stays
/// absent, which the frontend contract decodes as unavailable.
fn capabilities_payload(speech_available: bool) -> JsValue {
    let speech = js_sys::Object::new();
    js_sys::Reflect::set(
        &speech,
        &JsValue::from_str("available"),
        &JsValue::from_bool(speech_available),
    )
    .expect("set speechRecognition.available");

    let caps = js_sys::Object::new();
    js_sys::Reflect::set(
        &caps,
        &JsValue::from_str("speechRecognition"),
        &speech.into(),
    )
    .expect("set speechRecognition");
    caps.into()
}

/// Waits (bounded) until `remaining` drops to zero; panics on timeout so a
/// hung task fails the test instead of stalling the suite.
async fn wait_for_tasks(remaining: &Rc<Cell<u32>>) {
    for _ in 0..COMPLETION_TICKS {
        if remaining.get() == 0 {
            return;
        }
        gloo_timers::future::TimeoutFuture::new(10).await;
    }
    panic!("concurrent tasks did not finish within the wait budget");
}

#[wasm_bindgen_test]
async fn concurrent_first_callers_share_one_query_and_all_get_the_real_result() {
    let _serial = super::test_serial_lock().lock().await;
    reset_module_state();
    // Single-flight/cache mechanics exist only on plugin platforms: since
    // uwuwu#1098 plugin-less platforms skip the query before any invoke.
    let _ua = UserAgentOverride::install(ANDROID_UA);
    install_deferred_fake_tauri();

    let remaining = Rc::new(Cell::new(2_u32));
    let results: Rc<std::cell::RefCell<Vec<bool>>> = Rc::new(std::cell::RefCell::new(Vec::new()));
    for _ in 0..2 {
        let remaining = remaining.clone();
        let results = results.clone();
        spawn_local(async move {
            let available = device_ai::available(Feature::SpeechRecognition).await;
            results.borrow_mut().push(available);
            remaining.set(remaining.get() - 1);
        });
    }
    // The futures executor drains every queued caller in one microtask, so
    // this yield lands after all of them reached the shared-slot await.
    yield_microtask().await;
    assert_eq!(
        invoke_count(),
        1.0,
        "concurrent first callers share one plugin query"
    );
    settle_deferred_invoke(&capabilities_payload(true));
    wait_for_tasks(&remaining).await;

    let results = results.borrow();
    assert_eq!(
        results.len(),
        2,
        "both concurrent callers must have completed"
    );
    assert!(
        results.iter().all(|&available| available),
        "no caller may receive the synthetic unavailable: {results:?}"
    );

    reset_module_state();
}

#[wasm_bindgen_test]
async fn repeated_call_hits_the_cache_without_a_second_invoke() {
    let _serial = super::test_serial_lock().lock().await;
    reset_module_state();
    // Single-flight/cache mechanics exist only on plugin platforms: since
    // uwuwu#1098 plugin-less platforms skip the query before any invoke.
    let _ua = UserAgentOverride::install(ANDROID_UA);
    install_fake_tauri(&capabilities_payload(true));

    assert!(
        device_ai::available(Feature::SpeechRecognition).await,
        "first call resolves the query"
    );
    assert!(
        device_ai::available(Feature::SpeechRecognition).await,
        "second call reads the warm cache"
    );
    assert_eq!(
        invoke_count(),
        1.0,
        "cache hit must not re-invoke the plugin"
    );

    reset_module_state();
}

#[wasm_bindgen_test]
async fn an_unavailable_payload_is_cached_like_any_successful_query() {
    let _serial = super::test_serial_lock().lock().await;
    reset_module_state();
    // Single-flight/cache mechanics exist only on plugin platforms: since
    // uwuwu#1098 plugin-less platforms skip the query before any invoke.
    let _ua = UserAgentOverride::install(ANDROID_UA);
    install_fake_tauri(&capabilities_payload(false));

    assert!(
        !device_ai::available(Feature::SpeechRecognition).await,
        "unavailable capabilities resolve false"
    );
    assert!(
        !device_ai::available(Feature::SpeechRecognition).await,
        "the cached honest unavailable still serves false"
    );
    assert_eq!(
        invoke_count(),
        1.0,
        "an all-unavailable payload is a successful query and must be cached"
    );

    reset_module_state();
}

#[wasm_bindgen_test]
async fn a_failed_query_is_not_cached_so_the_next_call_retries() {
    let _serial = super::test_serial_lock().lock().await;
    reset_module_state();
    // uwuwu#1098: pin a plugin platform — see the module docs.
    let _ua = UserAgentOverride::install(ANDROID_UA);
    install_failing_tauri();

    assert!(
        !device_ai::available(Feature::SpeechRecognition).await,
        "a failed query routes to the fallback"
    );
    assert!(
        !device_ai::available(Feature::SpeechRecognition).await,
        "the retry also fails while the bridge stays down"
    );
    assert_eq!(
        invoke_count(),
        2.0,
        "failures are not cached — each call retries the query"
    );

    reset_module_state();
}

#[wasm_bindgen_test]
async fn a_synchronously_throwing_invoke_is_not_cached_so_the_next_call_retries() {
    let _serial = super::test_serial_lock().lock().await;
    reset_module_state();
    // uwuwu#1098: pin a plugin platform — see the module docs.
    let _ua = UserAgentOverride::install(ANDROID_UA);
    install_throwing_tauri();

    assert!(
        !device_ai::available(Feature::SpeechRecognition).await,
        "a bridge that cannot even start the call routes to the fallback"
    );
    assert!(
        !device_ai::available(Feature::SpeechRecognition).await,
        "the retry also fails while the bridge keeps throwing"
    );
    assert_eq!(
        invoke_count(),
        2.0,
        "a synchronous invoke failure must not be cached — each call retries"
    );

    reset_module_state();
}

#[wasm_bindgen_test]
async fn three_concurrent_first_callers_share_one_query_and_all_get_the_real_result() {
    let _serial = super::test_serial_lock().lock().await;
    reset_module_state();
    // Single-flight/cache mechanics exist only on plugin platforms: since
    // uwuwu#1098 plugin-less platforms skip the query before any invoke.
    let _ua = UserAgentOverride::install(ANDROID_UA);
    install_deferred_fake_tauri();

    let remaining = Rc::new(Cell::new(3_u32));
    let results: Rc<std::cell::RefCell<Vec<bool>>> = Rc::new(std::cell::RefCell::new(Vec::new()));
    for _ in 0..3 {
        let remaining = remaining.clone();
        let results = results.clone();
        spawn_local(async move {
            let available = device_ai::available(Feature::SpeechRecognition).await;
            results.borrow_mut().push(available);
            remaining.set(remaining.get() - 1);
        });
    }
    // All three callers are queued ahead of this yield: the assertion below
    // is taken before the query is allowed to settle, so a caller arriving
    // late cannot hide behind a warm cache.
    yield_microtask().await;
    assert_eq!(
        invoke_count(),
        1.0,
        "the shared query slot must survive until the query settles"
    );
    settle_deferred_invoke(&capabilities_payload(true));
    wait_for_tasks(&remaining).await;

    let results = results.borrow();
    assert_eq!(
        results.len(),
        3,
        "all three concurrent callers must have completed"
    );
    assert!(
        results.iter().all(|&available| available),
        "no caller may receive the synthetic unavailable: {results:?}"
    );

    reset_module_state();
}
