//! PIN: the `init_tracing` wiring in `lib.rs` (uwuwu#1454 test-review residual).
//!
//! The three `sentry.rs` bridge pins drive `ConsoleSentryLayer` through a
//! hand-built subscriber, so a regression in `lib.rs` — a dropped
//! `.with(ConsoleSentryLayer::new())`, a wrong `LevelFilter`, or a changed
//! `has_been_set` early return — leaves them green. Those globals cannot be
//! re-installed inside the shared lib-test binary (`log_capture` owns the
//! global subscriber there); a dedicated wasm test binary owns fresh global
//! state and drives the real function.
//!
//! Hermetic: a stub `window.Sentry.captureException` records the call. No
//! network and no live SDK — CI builds with an empty `SENTRY_DSN`, so
//! `sentry::init()` is a no-op and the stub is never replaced.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn init_tracing_wires_error_events_to_the_capture_bridge() {
    js_sys::eval(
        r#"(function() {
            window.__wiringCaptured = 0;
            window.__wiringMessage = '';
            window.Sentry = {
                captureException: function(e) {
                    window.__wiringCaptured++;
                    window.__wiringMessage = (e && e.message) ? e.message : '';
                },
                flush: function() {}
            };
        })();"#,
    )
    .expect("sentry stub installs");

    // Fresh binary: no dispatcher has been set, so `init_tracing` takes the
    // real path instead of its `has_been_set` early return.
    origa_ui::init_tracing();

    // Goes through the subscriber installed by `init_tracing` — the exact
    // wiring the other pins bypass with `with_default`.
    tracing::error!("uwuwu1454 wiring pin");

    let count = js_sys::eval("window.__wiringCaptured || 0")
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(-1.0);
    assert_eq!(
        count, 1.0,
        "init_tracing must register ConsoleSentryLayer so error! reaches captureException"
    );
    let msg = js_sys::eval("window.__wiringMessage || ''")
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    assert!(
        msg.contains("uwuwu1454 wiring pin"),
        "the routed message must survive the real wiring: {msg}"
    );

    let _ = js_sys::eval(
        "delete window.__wiringCaptured; delete window.__wiringMessage; delete window.Sentry;",
    );
}
