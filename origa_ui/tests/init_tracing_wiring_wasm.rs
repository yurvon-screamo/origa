//! PIN: the `init_tracing` wiring in `lib.rs` (uwuwu#1454 test-review residual).
//!
//! The three `sentry.rs` bridge pins drive `ConsoleSentryLayer` through a
//! hand-built subscriber, so a regression in `lib.rs` — a dropped
//! `.with(ConsoleSentryLayer::new())`, a missing `set_global_default`, or a
//! changed `has_been_set` early return — leaves them green. Those globals
//! cannot be re-installed inside the shared lib-test binary (`log_capture`
//! owns the global subscriber there); a dedicated wasm test binary owns fresh
//! global state and drives the real function.
//!
//! Max level gets its own pin below: WRONG filters fail loudly here (one
//! that cuts `error!`, or none at all — both control mutations go red), but
//! this binary is a debug build, so only the DEBUG half of the
//! dev=DEBUG/release=INFO contract is pinnable. The release INFO half is
//! documented, not tested.
//!
//! Hermetic: a stub `window.Sentry.captureException` records the call. No
//! network and no live SDK — CI builds with an empty `SENTRY_DSN`, so
//! `sentry::init()` is a no-op and the stub is never replaced.

#![cfg(target_arch = "wasm32")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Reads the wrapped-`console.debug` call counter (Low-1 test-review pin).
/// Missing counter degrades to -1 so a failure is loud, not silent.
fn debug_calls() -> f64 {
    js_sys::eval("window.__wiringDebugCalls ?? -1")
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(-1.0)
}

#[wasm_bindgen_test]
fn init_tracing_max_level_passes_debug_but_filters_trace() {
    // Wrap `console.debug` BEFORE `init_tracing`: the layer routes through
    // the live property, so the wrapper observes exactly what the layer
    // emits. `init_tracing` itself is idempotent (`has_been_set` early
    // return), so this test is order-independent against the wiring test
    // in the same binary.
    js_sys::eval(
        r#"(function() {
            window.__wiringDebugCalls = 0;
            window.__wiringOrigDebug = console.debug.bind(console);
            console.debug = function() {
                window.__wiringDebugCalls++;
                return window.__wiringOrigDebug.apply(console, arguments);
            };
        })();"#,
    )
    .expect("console.debug wrapper installs");

    origa_ui::init_tracing();
    let baseline = debug_calls();

    tracing::debug!("uwuwu1454 max-level pin");
    let after_debug = debug_calls();
    tracing::trace!("uwuwu1454 trace must stay filtered");
    let after_trace = debug_calls();

    // Restore BEFORE asserting so a red test cannot leak the wrapper into
    // the next test in this binary.
    js_sys::eval(
        "console.debug = window.__wiringOrigDebug; \
         delete window.__wiringOrigDebug; delete window.__wiringDebugCalls;",
    )
    .expect("console.debug wrapper restores");

    assert_eq!(
        after_debug - baseline,
        1.0,
        "debug! must reach the console in this (debug) build profile"
    );
    assert_eq!(
        after_trace - after_debug,
        0.0,
        "trace! must stay filtered by the max level"
    );
}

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
