#![allow(clippy::unwrap_used, clippy::expect_used)] // helpers of a WASM test module sit outside `#[test]` bodies
use super::init::{BEFORE_SEND_FN, DSN, ENVIRONMENT, RELEASE, init_with};
use super::queue::{PENDING_MESSAGES_KEY, sentry_global};
use super::*;
use js_sys::Reflect;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Empty DSN must not inject any `<script>` into `<head>`. Regression
/// guard for the dev/Dependabot disabled-Sentry path.
#[wasm_bindgen_test]
fn init_with_empty_dsn_is_noop() {
    let before = count_head_scripts();
    init_with("", "1.0.0", "test");
    let after = count_head_scripts();
    assert_eq!(
        before, after,
        "no <script> should be injected for empty DSN"
    );
}

/// Behavior test for the `beforeSend` predicate (uwuwu#1454 review): the
/// actual function object runs against SDK-shaped mock events. The live
/// RUST-4/R events carry `type='RuntimeError'`, `value='unreachable'` —
/// exactly the shape fingerprinted here; everything else must pass
/// through untouched.
#[wasm_bindgen_test]
fn before_send_fingerprints_real_unreachable_shape() {
    let f = js_sys::eval(&format!("({})", BEFORE_SEND_FN))
        .expect("beforeSend evaluates")
        .dyn_into::<js_sys::Function>()
        .expect("beforeSend is a function");

    let fingerprint_of = |json: &str| -> Option<String> {
        let ev = js_sys::JSON::parse(json).expect("mock event parses");
        let out = f.call1(&JsValue::UNDEFINED, &ev).expect("beforeSend runs");
        let fp = js_sys::Reflect::get(&out, &"fingerprint".into()).ok()?;
        let arr = fp.dyn_into::<js_sys::Array>().ok()?;
        arr.get(0).as_string()
    };

    // Live RUST-4/R shape → fingerprinted.
    assert_eq!(
        fingerprint_of(
            r#"{"exception":{"values":[{"type":"RuntimeError","value":"unreachable"}]}}"#
        )
        .as_deref(),
        Some("wasm-unreachable"),
        "the real unreachable shape must be fingerprinted"
    );
    // Same class, different message → untouched.
    assert_eq!(
        fingerprint_of(
            r#"{"exception":{"values":[{"type":"RuntimeError","value":"out of memory"}]}}"#
        ),
        None
    );
    // Same message, different class → untouched.
    assert_eq!(
        fingerprint_of(r#"{"exception":{"values":[{"type":"TypeError","value":"unreachable"}]}}"#),
        None
    );
    // No exception block → untouched.
    assert_eq!(fingerprint_of(r#"{"message":"plain"}"#), None);
}

/// Without `window.Sentry` the event is queued, not dropped.
#[wasm_bindgen_test]
fn capture_message_queues_until_the_loader_arrives() {
    let window = web_sys::window().expect("window");
    let _ = Reflect::set(
        &window,
        &JsValue::from_str(PENDING_MESSAGES_KEY),
        &js_sys::Array::new(),
    );
    let _ = Reflect::set(&window, &JsValue::from_str("Sentry"), &JsValue::UNDEFINED);

    capture_message("word_identity_cleanup", &[("removed", "2")]);

    let queue = Reflect::get(&window, &JsValue::from_str(PENDING_MESSAGES_KEY))
        .expect("queue must be readable");
    let queue = queue
        .dyn_into::<js_sys::Array>()
        .expect("queue is an array");
    assert_eq!(queue.length(), 1, "one event must wait for the loader");
    let entry = queue
        .get(0)
        .dyn_into::<js_sys::Object>()
        .expect("entry is an object");
    let msg = Reflect::get(&entry, &JsValue::from_str("msg"))
        .expect("entry message")
        .as_string();
    assert_eq!(msg.as_deref(), Some("word_identity_cleanup"));
}

/// A valid DSN must inject exactly one `<script>` with the expected
/// loader URL into `<head>`. Regression guard for the loader-injection
/// path (extract_public_key + inject_script + sentryOnLoad ordering).
#[wasm_bindgen_test]
fn init_with_dsn_injects_single_loader_script() {
    // Snapshot before so the test is order-independent across other
    // tests that may have already injected.
    let before = count_head_scripts();
    init_with(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    let after = count_head_scripts();

    assert_eq!(
        after - before,
        1,
        "exactly one <script> should be injected for a set DSN"
    );

    // The injected script's src must point at the Sentry loader CDN with
    // the public key extracted from the DSN.
    let last_src = last_head_script_src().unwrap_or_default();
    assert!(
        last_src.contains("js.sentry-cdn.com/abc123def456.min.js"),
        "injected script src must point at the Sentry loader CDN with the DSN public key, got: {last_src}"
    );

    // data-lazy="no" must be set so the loader fetches the full SDK
    // immediately (required for BrowserTracing to capture fetch calls
    // during dictionary loading).
    let last_data_lazy = last_head_script_data_lazy().unwrap_or_default();
    assert_eq!(
        last_data_lazy, "no",
        "injected script must have data-lazy=no for eager SDK loading"
    );
}

fn count_head_scripts() -> usize {
    let window = web_sys::window().expect("window");
    let document = window.document().expect("document");
    let head = document.head().expect("head");
    head.query_selector_all("script")
        .map(|nodes| nodes.length() as usize)
        .unwrap_or(0)
}

fn last_head_script_src() -> Option<String> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let head = document.head()?;
    let nodes = head.query_selector_all("script").ok()?;
    let last = nodes.item(nodes.length() - 1)?;
    let el = last.dyn_ref::<web_sys::Element>()?;
    el.get_attribute("src")
}

fn last_head_script_data_lazy() -> Option<String> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let head = document.head()?;
    let nodes = head.query_selector_all("script").ok()?;
    let last = nodes.item(nodes.length() - 1)?;
    let el = last.dyn_ref::<web_sys::Element>()?;
    el.get_attribute("data-lazy")
}

/// Reads the listener's own flush-attempt counter (set by
/// `flushPending` in the injected init script).
fn flush_attempts() -> u32 {
    js_sys::eval("window.__sentryFlushAttempts || 0")
        .ok()
        .and_then(|v| v.as_f64())
        .map(|v| v as u32)
        .unwrap_or(0)
}

fn dispatch_event(target: &str, event_type: &str) {
    let js = format!(
        "(function() {{ var e = new Event('{event_type}'); \
           ({target}).dispatchEvent(e); }})();"
    );
    js_sys::eval(&js).expect("event dispatch eval");
}

/// `pagehide` (iOS termination path) must reach `Sentry.flush` on the
/// live `window.Sentry`. Asserts both the listener's own attempt
/// counter (hermetic — unaffected by any SDK replacement) and the
/// stubbed flush call itself (the loader URL uses a fake key, so no
/// real SDK ever replaces the stub in the test browser).
#[wasm_bindgen_test]
fn background_flush_fires_on_pagehide() {
    init_with(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    js_sys::eval(
        "window.__stubFlushCount = 0; \
         window.Sentry = { flush: function() { window.__stubFlushCount++; } };",
    )
    .expect("flush stub eval");
    let before = flush_attempts();

    dispatch_event("window", "pagehide");

    assert_eq!(
        flush_attempts(),
        before + 1,
        "pagehide must run the background flush"
    );
    let stub_calls = js_sys::eval("window.__stubFlushCount || 0")
        .ok()
        .and_then(|v| v.as_f64())
        .map(|v| v as u32)
        .unwrap_or(0);
    assert_eq!(stub_calls, 1, "the flush must call window.Sentry.flush");
}

/// `visibilitychange` while the document is still visible must NOT
/// flush — the handler gates on `document.visibilityState === 'hidden'`.
#[wasm_bindgen_test]
fn background_flush_skips_while_visible() {
    init_with(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    let before = flush_attempts();

    dispatch_event("document", "visibilitychange");

    assert_eq!(
        flush_attempts(),
        before,
        "visibilitychange while visible must not flush"
    );
}

/// Poll `window.Sentry` until the loader-served SDK is up.
async fn wait_sentry(timeout_polls: u32) -> bool {
    for _ in 0..timeout_polls {
        if let Ok(g) = sentry_global() {
            if !g.is_undefined() && !g.is_null() {
                return true;
            }
        }
        sleep_ms(500).await;
    }
    false
}

async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// Hermetic `window.Sentry` stub for the delivery-bridge pins below.
/// Records `captureException`/`flush` calls. `window.Sentry` itself is
/// saved and restored by the shared [`SentryValueGuard`] (one `Drop`
/// for the restore lives there, not here); this struct's own `Drop`
/// only clears the `__bridge*` counter props. Keeps these tests off the
/// live SDK entirely: the `#[ignore]`d probes prove real delivery;
/// these pins make a regression in the bridge itself fail the ordinary
/// CI suite.
struct SentryCaptureStub {
    _guard: SentryValueGuard,
}

impl SentryCaptureStub {
    fn install() -> Self {
        js_sys::eval(
            r#"(function() {
                window.__bridgeCaptureCount = 0;
                window.__bridgeLastIsError = false;
                window.__bridgeLastMessage = '';
                window.__bridgeLastFingerprint = '';
                window.__bridgeMessageCount = 0;
                window.__bridgeLastMessageOptions = null;
                window.__bridgeFlushCount = 0;
                window.__bridgeFlushTimeout = -1;
                window.__pendingSentryStub = {
                    captureException: function(e, o) {
                        window.__bridgeCaptureCount++;
                        window.__bridgeLastIsError = (e instanceof Error);
                        window.__bridgeLastMessage = (e && e.message) ? e.message : '';
                        window.__bridgeLastFingerprint = (o && o.fingerprint)
                            ? JSON.stringify(o.fingerprint) : '';
                    },
                    captureMessage: function(m, o) {
                        window.__bridgeMessageCount++;
                        window.__bridgeLastMessageOptions = o || null;
                    },
                    flush: function(t) {
                        window.__bridgeFlushCount++;
                        window.__bridgeFlushTimeout = t;
                    }
                };
            })();"#,
        )
        .expect("sentry capture stub installs");
        let stub = js_sys::eval("window.__pendingSentryStub").expect("stub object");
        let _ = js_sys::eval("delete window.__pendingSentryStub;");
        Self {
            _guard: SentryValueGuard::install(stub),
        }
    }
}

impl Drop for SentryCaptureStub {
    fn drop(&mut self) {
        let _ = js_sys::eval(
            "delete window.__bridgeCaptureCount; delete window.__bridgeLastIsError; \
             delete window.__bridgeLastMessage; delete window.__bridgeLastFingerprint; \
             delete window.__bridgeMessageCount; delete window.__bridgeLastMessageOptions; \
             delete window.__bridgeFlushCount; delete window.__bridgeFlushTimeout;",
        );
    }
}

/// RAII override of `window.Sentry` with an arbitrary value — restores
/// the previous one on drop even if the test panics (unlike a manual
/// restore block). Shared by the no-SDK pin and the bootstrap pin.
struct SentryValueGuard {
    original: Option<JsValue>,
}

impl SentryValueGuard {
    fn install(value: JsValue) -> Self {
        let w: JsValue = web_sys::window().expect("test browser window").into();
        let key = JsValue::from_str("Sentry");
        let original = Reflect::get(&w, &key).ok();
        let _ = Reflect::set(&w, &key, &value);
        Self { original }
    }
}

impl Drop for SentryValueGuard {
    fn drop(&mut self) {
        let w: JsValue = web_sys::window().expect("test browser window").into();
        let key = JsValue::from_str("Sentry");
        match self.original.take() {
            Some(v) if !v.is_undefined() && !v.is_null() => {
                let _ = Reflect::set(&w, &key, &v);
            },
            _ => {
                let obj: js_sys::Object = w.unchecked_into();
                let _ = js_sys::Reflect::delete_property(&obj, &key);
            },
        }
    }
}

fn bridge_num(expr: &str) -> f64 {
    js_sys::eval(expr)
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(-1.0)
}

fn bridge_bool(expr: &str) -> bool {
    js_sys::eval(expr)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn bridge_str(expr: &str) -> String {
    js_sys::eval(expr)
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

/// Hole #1 delivery bridge: `capture_exception` must hand a real `Error`
/// to `window.Sentry.captureException` and kick `flush(2000)`. A regression
/// back to a bare string (which collapses every panic into one issue) or
/// a dropped flush (queued event never leaves the SDK buffer) fails here.
#[wasm_bindgen_test]
fn capture_exception_delivers_real_error_and_flushes() {
    let _stub = SentryCaptureStub::install();
    capture_exception("uwuwu1454 bridge pin");
    assert_eq!(
        bridge_num("window.__bridgeCaptureCount"),
        1.0,
        "exactly one captureException call"
    );
    assert!(
        bridge_bool("window.__bridgeLastIsError"),
        "must wrap in new Error so Sentry can group by stack"
    );
    assert!(
        bridge_str("window.__bridgeLastMessage").contains("uwuwu1454 bridge pin"),
        "message preserved on the Error"
    );
    assert_eq!(
        bridge_num("window.__bridgeFlushCount"),
        1.0,
        "flush kicked immediately after capture"
    );
    assert_eq!(
        bridge_num("window.__bridgeFlushTimeout"),
        2000.0,
        "flush budget is 2000 ms"
    );
    assert_eq!(
        bridge_str("window.__bridgeLastFingerprint"),
        r#"["ui","no-file","uwuwu1454 bridge pin"]"#,
        "the class rides on the captureException options as a fingerprint"
    );
}

/// `capture_exception` runs on every WASM panic, including Sentry-disabled
/// builds — it must never panic itself when `window.Sentry` is absent
/// (ADR-036 §5, uwuwu#1454). The RAII guard restores `window.Sentry` even
/// on panic, so a failure cannot leak into the next test.
#[wasm_bindgen_test]
fn capture_exception_without_sentry_does_not_panic() {
    let _guard = SentryValueGuard::install(JsValue::UNDEFINED);
    // A marker after the call proves execution continued past the bridge.
    let _ = js_sys::eval("window.__nopMarker = 1;");
    capture_exception("no sdk present"); // must not panic
    let _ = js_sys::eval("window.__nopMarker = 2;");
    assert_eq!(
        bridge_num("window.__nopMarker"),
        2.0,
        "the no-SDK path must return, not unwind"
    );
    let _ = js_sys::eval("delete window.__nopMarker;");
}

/// The revived error channel itself (audit hole #1): a `tracing::error!`
/// through `ConsoleSentryLayer` must reach `captureException`, while a
/// `warn!` must not be captured (this stub has no console-capture SDK, so
/// breadcrumb creation itself belongs to the live probe). This drives the
/// real layer — the `log_capture` subscriber tests elsewhere only pin the
/// emitted level, not the capture bridge, so without this pin the dead
/// channel could return with the whole wasm suite still green.
///
/// По проводке `init_tracing`: отдельный бинарник
/// `tests/init_tracing_wiring_wasm.rs` зовёт настоящий `init_tracing()`
/// в свежем процессе и гоняется в CI — остатка тут больше нет, кроме
/// обёртки panic-hook (`lib.rs:36-40`: старше PR и вне его дельты).
#[wasm_bindgen_test]
fn error_event_captures_but_warn_is_not_captured() {
    use tracing_subscriber::prelude::*;
    let _stub = SentryCaptureStub::install();

    let subscriber = tracing_subscriber::Registry::default()
        .with(crate::tracing_console::ConsoleSentryLayer::new());
    let mut err_line = 0u32;
    tracing::subscriber::with_default(subscriber, || {
        err_line = std::line!() + 1;
        tracing::error!("uwuwu1454 routed error");
        tracing::warn!("uwuwu1454 routed warn");
    });

    assert_eq!(
        bridge_num("window.__bridgeCaptureCount"),
        1.0,
        "only the ERROR routes to captureException; WARN is not captured"
    );
    let captured = bridge_str("window.__bridgeLastMessage");
    assert!(
        captured.contains("uwuwu1454 routed error"),
        "the captured Error carries the routed message: {captured}"
    );
    // The layer appends its own `[file:line]` from event metadata
    // (tracing_console.rs on_event) — the only non-ignored pin of this
    // locator besides the live probe's title (Common-7 code review).
    assert!(
        captured.contains(&format!("[origa_ui/src/sentry/wasm_tests.rs:{err_line}]")),
        "layer-owned source locator is present: {captured}"
    );
    // The locator names the file of the class; the line number stays
    // out of the fingerprint (uwuwu#3216).
    assert_eq!(
        bridge_str("window.__bridgeLastFingerprint"),
        r#"["ui","src/sentry/wasm_tests.rs","uwuwu1454 routed error"]"#,
        "a routed error is fingerprinted by its file and message head"
    );
}

/// A structural field makes the class: the degradation events of
/// `core/capabilities.rs` carry `features=` or `feature=`, and the
/// variable `reason=` must not reach the fingerprint.
#[wasm_bindgen_test]
fn error_event_with_structural_field_is_fingerprinted_by_it() {
    use tracing_subscriber::prelude::*;
    let _stub = SentryCaptureStub::install();

    let subscriber = tracing_subscriber::Registry::default()
        .with(crate::tracing_console::ConsoleSentryLayer::new());
    tracing::subscriber::with_default(subscriber, || {
        tracing::error!(
            feature = "native_picker",
            platform = "linux",
            reason = "query_failed:timeout",
            "capture capability unavailable on a platform that expects it"
        );
    });

    assert_eq!(
        bridge_num("window.__bridgeCaptureCount"),
        1.0,
        "the routed error reached captureException"
    );
    assert_eq!(
        bridge_str("window.__bridgeLastFingerprint"),
        r#"["ui","src/sentry/wasm_tests.rs","feature=native_picker"]"#,
        "the class is the structural token of the event's own file"
    );
}

/// A message queued before the loader leaves `sentryOnLoad` with its
/// fingerprint in the captureMessage options, not only with its tags.
#[wasm_bindgen_test]
fn queued_message_is_delivered_with_its_fingerprint() {
    let _guard = SentryValueGuard::install(JsValue::UNDEFINED);
    let window = web_sys::window().expect("window");
    let _ = Reflect::set(
        &window,
        &JsValue::from_str(PENDING_MESSAGES_KEY),
        &js_sys::Array::new(),
    );
    capture_message("word_identity_cleanup", &[("removed", "2")]);

    let stub = js_sys::eval(
        r#"(function() {
            window.__queuedMessageOptions = null;
            return {
                init: function() {},
                setTag: function() {},
                captureMessage: function(m, o) { window.__queuedMessageOptions = o; }
            };
        })()"#,
    )
    .expect("sdk stub builds");
    let _stub_guard = SentryValueGuard::install(stub);
    init_with(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    js_sys::eval("window.sentryOnLoad();").expect("sentryOnLoad runs");

    let options = js_sys::eval("window.__queuedMessageOptions").expect("options recorder");
    assert!(
        !options.is_null(),
        "the queued message must reach Sentry.captureMessage"
    );
    let fp = Reflect::get(&options, &"fingerprint".into())
        .expect("fingerprint option")
        .dyn_into::<js_sys::Array>()
        .expect("fingerprint is an array");
    let parts: Vec<String> = fp
        .iter()
        .map(|v| v.as_string().unwrap_or_default())
        .collect();
    assert_eq!(
        parts,
        ["ui".to_owned(), "word_identity_cleanup".to_owned()],
        "the queued message carries its class fingerprint"
    );
    let tags = Reflect::get(&options, &"tags".into()).expect("tags option");
    let removed = Reflect::get(&tags, &"removed".into()).expect("removed tag");
    assert_eq!(
        removed.as_string().as_deref(),
        Some("2"),
        "tags stay intact"
    );
    let _ = js_sys::eval("delete window.__queuedMessageOptions;");
}

/// Receiver half of hole #1: the injected bootstrap's `sentryOnLoad`
/// callback must actually call `Sentry.init` with the invariant options
/// and tag the layer. The generated-JS substring checks above cannot
/// catch a runtime error inside the callback — the very class that
/// killed the old capture receiver silently — so drive the real function
/// object against an `{ init, setTag }` stub.
///
/// `dsn`/`release`/`environment` are baked by the FIRST `init_with` in
/// the page (`__sentryFlushInstalled` guard), so pin the constants and
/// the `beforeSend` function's behavior, never those parameters —
/// otherwise the test becomes order-dependent.
#[wasm_bindgen_test]
fn sentry_on_load_configures_sdk_invariants() {
    let _ = js_sys::eval("window.__sdkInitOpts = null; window.__sdkTags = [];");
    let stub = js_sys::eval(
        r#"(function() {
            return {
                init: function(o) { window.__sdkInitOpts = o; },
                setTag: function(k, v) { window.__sdkTags.push([k, v]); }
            };
        })()"#,
    )
    .expect("sdk stub builds");
    let _guard = SentryValueGuard::install(stub);

    // Non-empty fake DSN: `init_with` is a no-op on an empty DSN and would
    // never install `sentryOnLoad`. The fake key means no real SDK loads.
    init_with(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    js_sys::eval("window.sentryOnLoad();").expect("sentryOnLoad runs");

    let opts = js_sys::eval("window.__sdkInitOpts").expect("init recorder");
    assert!(
        !opts.is_undefined() && !opts.is_null(),
        "sentryOnLoad must call Sentry.init"
    );
    let get = |k: &str| Reflect::get(&opts, &JsValue::from_str(k)).expect("read init opt");

    // beforeSend is a real function that fingerprints the live RUST-4/R
    // shape (`type='RuntimeError'`, `value='unreachable'`).
    let bf = get("beforeSend")
        .dyn_into::<js_sys::Function>()
        .expect("beforeSend is a function");
    let ev = js_sys::JSON::parse(
        r#"{"exception":{"values":[{"type":"RuntimeError","value":"unreachable"}]}}"#,
    )
    .expect("mock event parses");
    let out = bf.call1(&JsValue::UNDEFINED, &ev).expect("beforeSend runs");
    let fp = Reflect::get(&out, &"fingerprint".into())
        .expect("fingerprint field")
        .dyn_into::<js_sys::Array>()
        .expect("fingerprint is an array");
    assert_eq!(
        fp.get(0).as_string().as_deref(),
        Some("wasm-unreachable"),
        "beforeSend fingerprints the real unreachable shape"
    );

    assert_eq!(get("sendDefaultPii").as_bool(), Some(false));
    assert_eq!(get("enableLogs").as_bool(), Some(true));
    assert_eq!(get("tracesSampleRate").as_f64(), Some(1.0));

    let tags = js_sys::eval("window.__sdkTags")
        .expect("tag recorder")
        .dyn_into::<js_sys::Array>()
        .expect("tags array");
    assert!(
        tags.iter().any(|t| {
            let pair = t.dyn_into::<js_sys::Array>().expect("tag pair");
            pair.get(0).as_string().as_deref() == Some("layer")
                && pair.get(1).as_string().as_deref() == Some("ui")
        }),
        "setTag(\"layer\", \"ui\") must run"
    );
    let _ = js_sys::eval("delete window.__sdkInitOpts; delete window.__sdkTags;");
}

/// LIVE PROBE A — receiver pipe (uwuwu#1454 verification): `captureException`
/// against the real SDK the production loader URL serves. Compiled with
/// SENTRY_DSN/SENTRY_ENVIRONMENT baked in. `#[ignore]`-gated: an
/// early-returning test would be permanently green without asserting
/// anything (uwuwu#1454 review) — run explicitly, in a probe build only,
/// via `wasm-pack test … -- --include-ignored <filter>` with
/// SENTRY_ENVIRONMENT=probe (delivery is then verified by the event
/// landing in the probe environment, not by the exit code).
#[wasm_bindgen_test]
#[ignore = "live delivery probe — probe build only, run with --include-ignored (wasm-pack)"]
async fn live_probe_receiver_pipe() {
    if ENVIRONMENT != "probe" || DSN.is_empty() {
        return;
    }
    init_with(DSN, RELEASE, ENVIRONMENT);
    assert!(wait_sentry(40).await, "SDK did not load within 20s");

    // Direct receiver call — the exact surface the tracing layer uses.
    let g = sentry_global().expect("window.Sentry");
    let err = js_sys::Error::new("probe-a uwuwu1454 receiver pipe");
    let cap = Reflect::get(&g, &"captureException".into()).expect("captureException export");
    let cap_fn = cap
        .dyn_ref::<js_sys::Function>()
        .expect("captureException is a function");
    let _ = cap_fn.call1(&g, &err);

    // The layer fires flush(2000) internally; give the HTTP round-trip
    // its bounded window before the test page dies.
    sleep_ms(3000).await;
}

/// LIVE PROBE C — the revived error! channel end-to-end
/// (uwuwu#1454 verification): a real `tracing::error!` goes through the
/// `tracing_console` layer → console.error + captureException → Sentry.
/// `#[ignore]`-gated (see probe A).
#[wasm_bindgen_test]
#[ignore = "live delivery probe — probe build only, run with --include-ignored (wasm-pack)"]
async fn live_probe_error_channel() {
    if ENVIRONMENT != "probe" || DSN.is_empty() {
        return;
    }
    crate::init_tracing();
    assert!(wait_sentry(40).await, "SDK did not load within 20s");

    // The layer routes this to console.error + captureException.
    tracing::error!("probe-c uwuwu1454 error channel end-to-end");

    sleep_ms(3000).await;
}

/// LIVE PROBE (uwuwu#3216): three degradation-shaped `error!` events go
/// through the real layer and SDK: two classes by `features=` and one
/// same-class event with another `reason=`. The groups are read from
/// Sentry by REST after the run; `#[ignore]`-gated like probes A and C.
#[wasm_bindgen_test]
#[ignore = "live delivery probe — probe build only, run with --include-ignored (wasm-pack)"]
async fn live_probe_fingerprint() {
    if ENVIRONMENT != "probe" || DSN.is_empty() {
        return;
    }
    crate::init_tracing();
    assert!(wait_sentry(40).await, "SDK did not load within 20s");

    tracing::error!(
        "probe-3216 capture capability unavailable on a platform that expects it: features=live_microphone {}",
        "reason=probe_a"
    );
    tracing::error!(
        "probe-3216 capture capability unavailable on a platform that expects it: features=native_ocr {}",
        "reason=probe_b"
    );
    tracing::error!(
        "probe-3216 capture capability unavailable on a platform that expects it: features=live_microphone {}",
        "reason=probe_c"
    );

    sleep_ms(3000).await;
}
