//! WASM tests for [`crate::core::analytics::inject_umami`] — verify the ON
//! build path: with the default `UMAMI_WEBSITE_ID` (the wasm-test job does
//! not set `UMAMI_DISABLED`), injection must append a correctly configured
//! tracker script to `<head>`. The e2e guard (smoke.feature) covers the OFF
//! path instead; these two complement so neither regression is silent.

#![allow(clippy::unwrap_used, clippy::expect_used)] // WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
#![cfg(all(target_arch = "wasm32", test))]

use crate::core::analytics::{
    UMAMI_SCRIPT_SRC, identify, inject_umami, reset_identity, track_event,
};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// Remove trackers left by a previous test, inject a fresh one, return it.
/// Keeps the tests isolated — `inject_umami` itself is called exactly once
/// per app boot, so it has no built-in idempotency guard.
fn fresh_tracker_script() -> web_sys::Element {
    let document = web_sys::window()
        .expect("window in browser test")
        .document()
        .expect("document");
    let head = document.head().expect("test page has a <head>");
    while let Some(stale) = head
        .query_selector("script[data-website-id]")
        .expect("querySelector on <head>")
    {
        stale.remove();
    }
    inject_umami();
    head.query_selector("script[data-website-id]")
        .expect("querySelector on <head>")
        .expect("tracker script appended to <head>")
}

#[wasm_bindgen_test]
fn inject_umami_appends_tracker_script_to_head() {
    let script = fresh_tracker_script();

    assert_eq!(
        script.get_attribute("src").as_deref(),
        Some(UMAMI_SCRIPT_SRC)
    );
    assert_eq!(
        script.get_attribute("data-website-id").as_deref(),
        Some(env!("UMAMI_WEBSITE_ID"))
    );
}

/// ADR-054 post-mortem discipline: the collection endpoint must be pinned
/// explicitly and must equal the script origin's host, so the CSP host
/// (`tauri/build_config.rs`) and the beacons can never drift apart again.
#[wasm_bindgen_test]
fn inject_umami_pins_collection_endpoint_to_script_origin() {
    let script = fresh_tracker_script();

    let host_url = script
        .get_attribute("data-host-url")
        .expect("data-host-url attribute present");
    assert_eq!(host_url, "https://umami.origa.uwuwu.net");
    let src = script.get_attribute("src").expect("src attribute present");
    assert!(
        src.starts_with(&format!("{host_url}/")),
        "script {src} must be served from the pinned collection host {host_url}"
    );
}

#[wasm_bindgen_test]
fn inject_umami_sets_domain_allowlist_and_do_not_track() {
    let script = fresh_tracker_script();

    let domains = script
        .get_attribute("data-domains")
        .expect("data-domains attribute present");
    // The allow-list host is baked from TRAILBASE_URL. Derive the
    // expectation from that value so both build contexts pass.
    let without_scheme = env!("TRAILBASE_URL")
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let app_host = match without_scheme.split_once(':') {
        Some((host, _)) => host,
        None => without_scheme,
    };
    // The first entry is the build-time app host; the other two are
    // Tauri aliases. A plain contains() would pass for a localhost host
    // through the alias tail even when the first entry is wrong.
    assert_eq!(domains.split(',').next(), Some(app_host), "got: {domains}");
    assert!(domains.contains("tauri.localhost"), "got: {domains}");
    assert!(domains.contains("localhost"), "got: {domains}");
    assert_eq!(
        script.get_attribute("data-do-not-track").as_deref(),
        Some("true")
    );
}

// ═══════════════════════════════════════════════════════════════════════
// track_event (programmatic events, ADR-054 §5)
// ═══════════════════════════════════════════════════════════════════════

/// Remove the `umami` global and every queue/flusher artifact a previous
/// test left on the shared test page. The real tracker (if the page ever
/// fetched one) would overwrite `umami` on its own, so deletion cannot
/// break it here.
fn reset_umami_global(window: &web_sys::Window) {
    // A flusher left running by a previous test keeps its interval and
    // would drain the next test's queue.
    js_sys::Function::new_no_args("clearInterval(window.__umami_flush_timer);")
        .call0(window.as_ref())
        .expect("clear the flusher timer");
    for global in [
        "umami",
        "__umami_test_calls",
        "__umami_pending",
        "__umami_enqueue",
        "__umami_flush_timer",
        "__umami_flush_tries",
        "__umami_identify",
        "__umami_identified",
    ] {
        let _ = js_sys::Reflect::delete_property(window, &wasm_bindgen::JsValue::from_str(global));
    }
}

#[wasm_bindgen_test]
fn track_event_calls_umami_track_with_this_name_and_props() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    // Spy: a `track` method recording name, data and the receiver, so the
    // contract `umami.track(name, data)` with `this` = the umami object is
    // asserted end-to-end (a detached receiver is exactly the silent-drop
    // failure mode this guard exists for).
    let track_fn = js_sys::Function::new_with_args(
        "name, data",
        "window.__umami_test_calls.push({ receiver: this, name: name, data: data });",
    );
    let umami = js_sys::Object::new();
    js_sys::Reflect::set(&umami, &wasm_bindgen::JsValue::from_str("track"), &track_fn)
        .expect("set track on umami");
    js_sys::Reflect::set(&window, &wasm_bindgen::JsValue::from_str("umami"), &umami)
        .expect("set umami global");
    js_sys::Reflect::set(
        &window,
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        &js_sys::Array::new().into(),
    )
    .expect("set call log");

    track_event(
        "onboarding_intro_start",
        &[("locale", "ru"), ("device", "desktop")],
    );

    let calls = js_sys::Reflect::get(
        &window,
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
    )
    .expect("call log present");
    let calls: js_sys::Array = calls.dyn_into().expect("call log is an array");
    assert_eq!(calls.length(), 1, "exactly one track call expected");

    let call = calls.get(0);
    let receiver = js_sys::Reflect::get(&call, &wasm_bindgen::JsValue::from_str("receiver"))
        .expect("receiver recorded");
    // JsValue's `==` is `Object.is` — identity for the same object, exactly
    // what the receiver assertion needs.
    let receiver_is_umami = receiver == wasm_bindgen::JsValue::from(umami.clone());
    assert!(
        receiver_is_umami,
        "track must be invoked with the umami object as `this`"
    );

    let name = js_sys::Reflect::get(&call, &wasm_bindgen::JsValue::from_str("name"))
        .expect("name recorded")
        .as_string()
        .expect("name is a string");
    assert_eq!(name, "onboarding_intro_start");

    let data = js_sys::Reflect::get(&call, &wasm_bindgen::JsValue::from_str("data"))
        .expect("data recorded");
    let locale = js_sys::Reflect::get(&data, &wasm_bindgen::JsValue::from_str("locale"))
        .expect("locale prop")
        .as_string()
        .expect("locale is a string");
    assert_eq!(locale, "ru");
    let device = js_sys::Reflect::get(&data, &wasm_bindgen::JsValue::from_str("device"))
        .expect("device prop")
        .as_string()
        .expect("device is a string");
    assert_eq!(device, "desktop");

    reset_umami_global(&window);
}

/// Bounded poll step for state-based waits in this suite: the caller watches
/// an observable value and sleeps only between probes, never past a guessed
/// flusher tick.
async fn sleep_ms(window: &web_sys::Window, ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

#[wasm_bindgen_test]
fn track_event_without_tracker_queues_event_without_installing_tracker() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    // With no tracker installed the event must be buffered exactly once,
    // with its name and props intact, and the call must not install a
    // tracker as a side effect. Delivery or give-up belongs to the flusher.
    track_event("orphan_event", &[("locale", "en")]);

    let pending =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("pending queue installed by the no-tracker path");
    let pending: js_sys::Array = pending.dyn_into().expect("pending queue is an array");
    assert_eq!(
        pending.length(),
        1,
        "a tracker-less event must be queued exactly once"
    );
    let queued = pending.get(0);
    let name = js_sys::Reflect::get(&queued, &wasm_bindgen::JsValue::from_str("name"))
        .expect("queued name")
        .as_string()
        .expect("queued name is a string");
    assert_eq!(name, "orphan_event");
    let data = js_sys::Reflect::get(&queued, &wasm_bindgen::JsValue::from_str("data"))
        .expect("queued data");
    let locale = js_sys::Reflect::get(&data, &wasm_bindgen::JsValue::from_str("locale"))
        .expect("queued locale")
        .as_string()
        .expect("queued locale is a string");
    assert_eq!(locale, "en");
    let umami = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("umami"))
        .expect("umami global probe");
    assert!(
        umami.is_undefined(),
        "track_event must not install a tracker when none was loaded"
    );

    reset_umami_global(&window);
}

#[wasm_bindgen_test]
async fn track_event_queues_until_tracker_appears_and_flushes_in_order() {
    use wasm_bindgen::JsCast;

    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    // Cold start: the tracker is absent, both events must be queued.
    track_event("queued_first", &[("locale", "ru")]);
    track_event("queued_second", &[("device", "desktop")]);

    // The tracker "loads": install the spy AFTER the events were queued.
    let track_fn = js_sys::Function::new_with_args(
        "name, data",
        "window.__umami_test_calls.push({ receiver: this, name: name, data: data });",
    );
    let umami = js_sys::Object::new();
    js_sys::Reflect::set(&umami, &wasm_bindgen::JsValue::from_str("track"), &track_fn)
        .expect("set track on umami");
    js_sys::Reflect::set(&window, &wasm_bindgen::JsValue::from_str("umami"), &umami)
        .expect("set umami global");
    js_sys::Reflect::set(
        &window,
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        &js_sys::Array::new().into(),
    )
    .expect("set call log");

    // Wait for the observable state — both events in the spy's log — not
    // for a guessed 500 ms past one 200 ms flusher tick. On a slow browser
    // the old sleep sampled an empty queue; on a fast one it wasted time.
    let deadline = js_sys::Date::now() + 2_000.0;
    let calls = loop {
        let log = js_sys::Reflect::get(
            &window,
            &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        )
        .expect("call log present");
        let calls: js_sys::Array = log.dyn_into().expect("call log is an array");
        if calls.length() >= 2 {
            break calls;
        }
        assert!(
            js_sys::Date::now() < deadline,
            "queued events did not flush within 2000 ms: {} call(s)",
            calls.length()
        );
        sleep_ms(&window, 20).await;
    };
    assert_eq!(calls.length(), 2, "both queued events must flush");

    let first_name = js_sys::Reflect::get(&calls.get(0), &wasm_bindgen::JsValue::from_str("name"))
        .expect("first name")
        .as_string()
        .expect("string");
    assert_eq!(first_name, "queued_first", "FIFO order required");
    let second_name = js_sys::Reflect::get(&calls.get(1), &wasm_bindgen::JsValue::from_str("name"))
        .expect("second name")
        .as_string()
        .expect("string");
    assert_eq!(second_name, "queued_second", "FIFO order required");

    let first_data = js_sys::Reflect::get(&calls.get(0), &wasm_bindgen::JsValue::from_str("data"))
        .expect("first data");
    let locale = js_sys::Reflect::get(&first_data, &wasm_bindgen::JsValue::from_str("locale"))
        .expect("locale prop")
        .as_string()
        .expect("string");
    assert_eq!(locale, "ru");

    reset_umami_global(&window);
}

/// Branch B (uwuwu#2594): expiry is per-event. A stale entry aged past
/// the bound drops on the next tick while a fresh entry queued at the
/// same moment survives and flushes when the tracker appears — the old
/// drop-all flusher discarded both together at 10 s.
#[wasm_bindgen_test]
async fn track_event_expires_only_stale_pending_entries() {
    use wasm_bindgen::JsCast;

    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    track_event("fresh_event", &[("locale", "ru")]);

    // Age one entry artificially past any bound: push a stale twin
    // directly into the queue the flusher owns.
    let pending_value =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("pending queue installed");
    let pending: js_sys::Array = pending_value.dyn_into().expect("pending queue is an array");
    assert_eq!(pending.length(), 1, "fresh event queued before aging");
    let stale = js_sys::Object::new();
    js_sys::Reflect::set(
        &stale,
        &wasm_bindgen::JsValue::from_str("name"),
        &wasm_bindgen::JsValue::from_str("stale_event"),
    )
    .expect("set stale name");
    js_sys::Reflect::set(
        &stale,
        &wasm_bindgen::JsValue::from_str("data"),
        &js_sys::Object::new(),
    )
    .expect("set stale data");
    js_sys::Reflect::set(
        &stale,
        &wasm_bindgen::JsValue::from_str("enqueuedAt"),
        &wasm_bindgen::JsValue::from_f64(js_sys::Date::now() - 120_000.0),
    )
    .expect("set stale enqueuedAt");
    pending.push(&stale);

    // The tracker appears: the next tick must drop the stale entry and
    // deliver only the fresh one.
    let track_fn = js_sys::Function::new_with_args(
        "name, data",
        "window.__umami_test_calls.push({ name: name, data: data });",
    );
    let umami = js_sys::Object::new();
    js_sys::Reflect::set(&umami, &wasm_bindgen::JsValue::from_str("track"), &track_fn)
        .expect("set track on umami");
    js_sys::Reflect::set(&window, &wasm_bindgen::JsValue::from_str("umami"), &umami)
        .expect("set umami global");
    js_sys::Reflect::set(
        &window,
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        &js_sys::Array::new().into(),
    )
    .expect("set call log");

    let deadline = js_sys::Date::now() + 2_000.0;
    let calls = loop {
        let log = js_sys::Reflect::get(
            &window,
            &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        )
        .expect("call log present");
        let calls: js_sys::Array = log.dyn_into().expect("call log is an array");
        if calls.length() >= 1 {
            break calls;
        }
        assert!(
            js_sys::Date::now() < deadline,
            "fresh event did not flush within 2000 ms"
        );
        sleep_ms(&window, 20).await;
    };
    assert_eq!(calls.length(), 1, "only the fresh event flushes");
    let name = js_sys::Reflect::get(&calls.get(0), &wasm_bindgen::JsValue::from_str("name"))
        .expect("flushed name")
        .as_string()
        .expect("string");
    assert_eq!(name, "fresh_event", "the stale entry must have expired");

    reset_umami_global(&window);
}

/// `window.umami` present but `track` not yet callable is the
/// not-ready state, not a drop: the event must queue and flush once
/// `track` appears. Defensive parity with the absent-tracker branch
/// (uwuwu#2594); no CI sample has isolated this state — the
/// attributed first-event losses were e2e document handoffs.
#[wasm_bindgen_test]
async fn track_event_queues_when_umami_present_without_track() {
    use wasm_bindgen::JsCast;

    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    // Tracker object exists, callable track does not (yet).
    js_sys::Reflect::set(
        &window,
        &wasm_bindgen::JsValue::from_str("umami"),
        &js_sys::Object::new(),
    )
    .expect("set trackless umami global");

    track_event("early_event", &[("locale", "ru")]);

    let pending_value =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("event must queue while track is not callable");
    let pending: js_sys::Array = pending_value.dyn_into().expect("pending queue is an array");
    assert_eq!(pending.length(), 1, "early event queued exactly once");

    // track becomes callable: the queued event flushes through it.
    let track_fn = js_sys::Function::new_with_args(
        "name, data",
        "window.__umami_test_calls.push({ name: name, data: data });",
    );
    let umami = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("umami"))
        .expect("trackless umami global still present");
    js_sys::Reflect::set(&umami, &wasm_bindgen::JsValue::from_str("track"), &track_fn)
        .expect("install track");
    js_sys::Reflect::set(
        &window,
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        &js_sys::Array::new().into(),
    )
    .expect("set call log");

    let deadline = js_sys::Date::now() + 2_000.0;
    let calls = loop {
        let log = js_sys::Reflect::get(
            &window,
            &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        )
        .expect("call log present");
        let calls: js_sys::Array = log.dyn_into().expect("call log is an array");
        if calls.length() >= 1 {
            break calls;
        }
        assert!(
            js_sys::Date::now() < deadline,
            "queued early event did not flush within 2000 ms"
        );
        sleep_ms(&window, 20).await;
    };
    let name = js_sys::Reflect::get(&calls.get(0), &wasm_bindgen::JsValue::from_str("name"))
        .expect("flushed name")
        .as_string()
        .expect("string");
    assert_eq!(name, "early_event");

    reset_umami_global(&window);
}

// ═══════════════════════════════════════════════════════════════════════
// identify (uwuwu#3140)
// ═══════════════════════════════════════════════════════════════════════

/// Spy tracker: `track` and `identify` record their receiver, key and data.
fn install_spy(window: &web_sys::Window, with_identify: bool) {
    js_sys::Reflect::set(
        window,
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
        &js_sys::Array::new().into(),
    )
    .expect("set call log");
    let make = |method: &str| {
        js_sys::Function::new_with_args(
            "key, data",
            &format!(
                "window.__umami_test_calls.push({{ method: '{method}', receiver: this, key: key, data: data }});"
            ),
        )
    };
    let umami = js_sys::Object::new();
    js_sys::Reflect::set(
        &umami,
        &wasm_bindgen::JsValue::from_str("track"),
        &make("track"),
    )
    .expect("set track");
    if with_identify {
        js_sys::Reflect::set(
            &umami,
            &wasm_bindgen::JsValue::from_str("identify"),
            &make("identify"),
        )
        .expect("set identify");
    }
    js_sys::Reflect::set(window, &wasm_bindgen::JsValue::from_str("umami"), &umami)
        .expect("set umami global");
}

fn call(index: u32, field: &str) -> String {
    let calls: js_sys::Array = js_sys::Reflect::get(
        &web_sys::window().expect("window"),
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
    )
    .expect("call log")
    .dyn_into()
    .expect("array");
    let call = calls.get(index);
    let value = js_sys::Reflect::get(&call, &wasm_bindgen::JsValue::from_str(field))
        .expect("field recorded");
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}

fn call_count() -> u32 {
    let calls: js_sys::Array = js_sys::Reflect::get(
        &web_sys::window().expect("window"),
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
    )
    .expect("call log")
    .dyn_into()
    .expect("array");
    calls.length()
}

fn session_data_keys() -> Vec<String> {
    let window = web_sys::window().expect("window");
    let calls: js_sys::Array = js_sys::Reflect::get(
        &window,
        &wasm_bindgen::JsValue::from_str("__umami_test_calls"),
    )
    .expect("call log")
    .dyn_into()
    .expect("array");
    let data = js_sys::Reflect::get(&calls.get(0), &wasm_bindgen::JsValue::from_str("data"))
        .expect("data recorded");
    js_sys::Object::keys(&data.dyn_into::<js_sys::Object>().expect("object"))
        .iter()
        .map(|k| k.as_string().expect("string key"))
        .collect()
}

const USER_ID: &str = "01ABCDEFGHJKLMNOPQRSTUVWX";

/// Red-first pin of the task: the identify goes through `umami.identify`
/// with the id as a string, the umami object as receiver and exactly the
/// three session data keys — no email.
#[wasm_bindgen_test]
fn identify_calls_umami_identify_with_id_and_session_data() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);
    install_spy(&window, true);

    identify(
        USER_ID,
        &[("locale", "en"), ("jlpt", "N5"), ("platform", "web")],
    );

    assert_eq!(call_count(), 1);
    assert_eq!(call(0, "method"), "identify");
    assert_eq!(call(0, "key"), USER_ID);
    assert_eq!(session_data_keys(), ["locale", "jlpt", "platform"]);
    let body = format!("{} {}", call(0, "key"), call(0, "data"));
    assert!(!body.contains('@'), "no email in the identify: {body}");
    assert!(
        js_sys::Reflect::get(
            &window,
            &wasm_bindgen::JsValue::from_str("__umami_identified")
        )
        .expect("flag")
        .as_bool()
        .expect("bool"),
        "a sent identify marks the document"
    );

    reset_umami_global(&window);
}

/// Tracker not ready: identify waits, then goes out before the event queued
/// after it.
#[wasm_bindgen_test]
async fn identify_queues_and_flushes_before_later_events() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    identify(USER_ID, &[("locale", "en")]);
    track_event("after_identify", &[]);

    let pending: js_sys::Array =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("queue")
            .dyn_into()
            .expect("array");
    assert_eq!(pending.length(), 2, "identify and the event wait together");

    install_spy(&window, true);
    let deadline = js_sys::Date::now() + 2_000.0;
    while call_count() < 2 {
        assert!(js_sys::Date::now() < deadline, "queue did not flush");
        sleep_ms(&window, 20).await;
    }
    assert_eq!(call(0, "method"), "identify", "identify leads the queue");
    assert_eq!(call(1, "key"), "after_identify");

    reset_umami_global(&window);
}

/// An identify aged past the event expiry bound is NOT dropped: identify
/// entries are exempt from expiry, because nothing re-sends them — an
/// expired identify would leave the session anonymous for good. When the
/// tracker finally appears the aged identify is delivered, ahead of the
/// event queued after it (uwuwu#3140 review round 2: pins delivery in the
/// spy tracker, not only the queue shape).
#[wasm_bindgen_test]
async fn aged_identify_is_delivered_before_later_events() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    identify(USER_ID, &[("locale", "en")]);
    let queue = |window: &web_sys::Window| -> js_sys::Array {
        js_sys::Reflect::get(window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("queue")
            .dyn_into()
            .expect("array")
    };
    // Age the identify past the bound and let ticks run.
    let stale = queue(&window).get(0);
    js_sys::Reflect::set(
        &stale,
        &wasm_bindgen::JsValue::from_str("enqueuedAt"),
        &wasm_bindgen::JsValue::from_f64(js_sys::Date::now() - 120_000.0),
    )
    .expect("age");
    sleep_ms(&window, 500).await;
    assert_eq!(
        queue(&window).length(),
        1,
        "the aged identify survives the expiry ticks"
    );

    track_event("late_event", &[]);
    install_spy(&window, true);
    let deadline = js_sys::Date::now() + 2_000.0;
    while call_count() < 2 {
        assert!(js_sys::Date::now() < deadline, "queue did not flush");
        sleep_ms(&window, 20).await;
    }
    assert_eq!(call(0, "method"), "identify", "identify delivered first");
    assert_eq!(call(0, "key"), USER_ID);
    assert_eq!(call(1, "key"), "late_event", "event follows the identify");

    reset_umami_global(&window);
}

/// The other delivery path of an aged identify: the tracker becomes ready
/// and no event is queued after it. The ready tick must put the waiting
/// identify back at the head of the drained queue (review round 2, Low:
/// this branch was unpinned because the sibling test queues an event
/// first).
#[wasm_bindgen_test]
async fn aged_identify_is_delivered_when_tracker_appears_without_new_event() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    identify(USER_ID, &[("locale", "en")]);
    let queue: js_sys::Array =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("queue")
            .dyn_into()
            .expect("array");
    js_sys::Reflect::set(
        &queue.get(0),
        &wasm_bindgen::JsValue::from_str("enqueuedAt"),
        &wasm_bindgen::JsValue::from_f64(js_sys::Date::now() - 120_000.0),
    )
    .expect("age");
    sleep_ms(&window, 500).await;

    // No `track_event` here: only the tracker appears.
    install_spy(&window, true);
    let deadline = js_sys::Date::now() + 2_000.0;
    while call_count() < 1 {
        assert!(
            js_sys::Date::now() < deadline,
            "the waiting identify was not delivered by the ready tick"
        );
        sleep_ms(&window, 20).await;
    }
    assert_eq!(call_count(), 1, "only the identify goes out");
    assert_eq!(call(0, "method"), "identify");
    assert_eq!(call(0, "key"), USER_ID);

    reset_umami_global(&window);
}

/// Reset reports a sent identify, forgets it, and drops an unsent one so a
/// logout never identifies the next session.
#[wasm_bindgen_test]
fn reset_identity_reports_and_forgets_the_identify() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);
    assert!(!reset_identity(), "no identify in this document yet");

    identify(USER_ID, &[("locale", "en")]);
    let queue = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
        .expect("queue")
        .dyn_into::<js_sys::Array>()
        .expect("array");
    assert_eq!(queue.length(), 1, "unsent identify waits");
    assert!(!reset_identity(), "an unsent identify needs no reload");
    let remaining =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("queue after reset")
            .dyn_into::<js_sys::Array>()
            .expect("array");
    assert_eq!(remaining.length(), 0, "the unsent identify is dropped");
    track_event("after_logout", &[]);
    let queue = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
        .expect("queue")
        .dyn_into::<js_sys::Array>()
        .expect("array");
    assert_eq!(queue.length(), 1, "the dropped identify is not re-queued");

    install_spy(&window, true);
    identify(USER_ID, &[("locale", "en")]);
    assert!(reset_identity(), "a sent identify asks for the reload");
    assert!(!reset_identity(), "the flag clears after the first read");
    assert!(
        js_sys::Reflect::get(
            &window,
            &wasm_bindgen::JsValue::from_str("__umami_identified")
        )
        .expect("flag")
        .is_falsy(),
        "document marked anonymous again"
    );

    reset_umami_global(&window);
}

/// Slow tracker: the queue survives several flusher ticks before the
/// tracker appears, and an event queued after a tick is not lost. Each
/// tick replaces the queue array, so a tick reading a stale array drops
/// everything queued after the first one (seen live in uwuwu#3140: the
/// tracker loaded 8 s late and `onboarding_intro_start` never left).
#[wasm_bindgen_test]
async fn entries_queued_after_a_tick_survive_until_the_tracker_appears() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_global(&window);

    track_event("before_first_tick", &[("locale", "ru")]);
    sleep_ms(&window, 650).await;
    track_event("after_several_ticks", &[("locale", "ru")]);
    sleep_ms(&window, 450).await;

    install_spy(&window, true);
    let deadline = js_sys::Date::now() + 2_000.0;
    while call_count() < 2 {
        assert!(js_sys::Date::now() < deadline, "queue did not flush");
        sleep_ms(&window, 20).await;
    }
    assert_eq!(call(0, "key"), "before_first_tick", "FIFO order required");
    assert_eq!(call(1, "key"), "after_several_ticks", "queued after a tick");

    reset_umami_global(&window);
}
