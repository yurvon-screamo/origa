//! Bootstrap: inject the loader script, install `sentryOnLoad` first.
//!
//! The `beforeSend` predicate fingerprints the stack-less
//! `RuntimeError: unreachable` family (RUST-4/R) into a single group;
//! the pending queue drains inside `sentryOnLoad`.

use super::inject::{extract_public_key, inject_script};
use super::queue::PENDING_MESSAGES_KEY;

/// Build-time-injected Sentry configuration. Empty values disable Sentry
/// (the dev/Dependabot path). See `build.rs`.
pub(super) const DSN: &str = env!("SENTRY_DSN_UI");

/// Compile-time Sentry DSN for the UI layer (ADR-055). Empty = Sentry is
/// compiled out (dev/e2e builds) — the only legitimate trigger of the
/// feedback form's "available in release builds" info state.
pub fn dsn_ui() -> &'static str {
    DSN
}

pub(super) const RELEASE: &str = env!("SENTRY_RELEASE_UI");

pub(super) const ENVIRONMENT: &str = env!("SENTRY_ENVIRONMENT_UI");

/// Initialise Sentry by injecting the loader script and configuring the SDK.
///
/// No-op when `SENTRY_DSN_UI` is empty (dev/Dependabot builds). Defensive
/// against missing `window`/`document` (SSR contexts, headless test runners).
///
/// The actual `Sentry.init` call is deferred until the loader script has
/// loaded via its `window.sentryOnLoad` callback hook, which we install
/// *before* injecting the script to avoid losing the callback if the script
/// is served from HTTP cache and loads synchronously (ADR-036 §4).
pub fn init() {
    init_with(DSN, RELEASE, ENVIRONMENT);
}

/// Parameterised entry point used by `init()` and the wasm-bindgen tests.
/// Split out so tests can drive the loader-injection logic with arbitrary
/// DSN/release/environment values without depending on compile-time env.
pub(crate) fn init_with(dsn: &str, release: &str, environment: &str) {
    if dsn.is_empty() {
        tracing::debug!("[sentry] disabled (no SENTRY_DSN_UI)");
        return;
    }

    let Some(public_key) = extract_public_key(dsn) else {
        tracing::warn!("[sentry] could not parse public key from DSN, disabling");
        return;
    };

    let Some(window) = web_sys::window() else {
        tracing::warn!("[sentry] no global window, skipping init");
        return;
    };
    let Some(document) = window.document() else {
        tracing::warn!("[sentry] no document, skipping init");
        return;
    };
    let Some(head) = document.head() else {
        tracing::warn!("[sentry] no <head>, skipping init");
        return;
    };

    // 1. Install `window.sentryOnLoad` BEFORE injecting the script so the
    //    loader invokes it even when it loads synchronously from cache.
    //
    //    Background flush: iOS/Android suspend the WebView on
    //    backgrounding, freezing the SDK's async transport — queued
    //    events die unflushed (the exact blind spot that hid the
    //    2026-09 sync-error reports from RC builds). The listeners are
    //    registered immediately (NOT inside `sentryOnLoad`): before the
    //    loader finishes, `window.Sentry` is undefined and the flush is a
    //    no-op; once loaded, `visibilitychange → hidden` and `pagehide`
    //    both push the queue out while the page is still alive.
    let init_js = build_init_js(dsn, release, environment);
    if let Err(e) = js_sys::eval(&init_js) {
        tracing::warn!("[sentry] failed to install sentryOnLoad: {:?}", e);
        return;
    }

    // 2. Inject the loader script. `defer` is intentionally NOT set: it is a
    //    no-op on dynamically-inserted <script> elements per HTML spec, and
    //    `sentryOnLoad` above already gates the actual init.
    let loader_url = format!("https://js.sentry-cdn.com/{public_key}.min.js");
    if let Err(e) = inject_script(&document, &head, &loader_url) {
        tracing::warn!("[sentry] failed to inject loader script: {:?}", e);
        return;
    }

    tracing::info!(
        "[sentry] enabled (release={}, environment={})",
        release,
        environment
    );
}

/// The `beforeSend` predicate of the bootstrap init: stack-less WASM traps
/// group poorly — every "RuntimeError: unreachable" lands in one card so
/// one failure class is one issue (page context stays on the event's tags).
/// SDK event shape: the error class is in `type`, the message in `value`
/// (verified against live RUST-4/R events). A standalone const so the wasm
/// test suite evaluates the actual function object against SDK-shaped mock
/// events — a substring match on the generated JS proves nothing about
/// behavior.
pub(crate) const BEFORE_SEND_FN: &str = r#"function(event) {
    try {
        var v = event && event.exception
            && event.exception.values
            && event.exception.values[0] || null;
        if (v && v.type === 'RuntimeError' && v.value === 'unreachable') {
            event.fingerprint = ['wasm-unreachable'];
        }
    } catch (e) { /* never drop an event over grouping */ }
    return event;
}"#;

/// Build the `sentryOnLoad` bootstrap JS executed before the loader script
/// is injected (ADR-036 §4: installed BEFORE the script tag so a
/// cache-served synchronous load cannot miss the callback). Error delivery
/// does NOT go through a console capture integration — the full story
/// lives in the ADR-036 addendum. The `beforeSend` fingerprints the
/// stack-less `RuntimeError: unreachable` family (RUST-4/R) into a single
/// group: raw frames are `wasm-function[N]` addresses without symbols, and
/// page-level signal stays on the event's `transaction`/`url` tags.
pub(crate) fn build_init_js(dsn: &str, release: &str, environment: &str) -> String {
    format!(
        r#"(function() {{
            if (window.__sentryFlushInstalled) {{
                return;
            }}
            window.__sentryFlushInstalled = true;
            var flushPending = function() {{
                // Own attempt counter: hermetic for tests (the loader from a
                // prior init can replace `window.Sentry` with the real SDK
                // at any async point) and a cheap breadcrumb for debugging.
                window.__sentryFlushAttempts = (window.__sentryFlushAttempts || 0) + 1;
                try {{
                    if (window.Sentry && typeof window.Sentry.flush === 'function') {{
                        window.Sentry.flush(2000);
                    }}
                }} catch (e) {{ /* never throw from a lifecycle handler */ }}
            }};
            document.addEventListener('visibilitychange', function() {{
                if (document.visibilityState === 'hidden') {{
                    flushPending();
                }}
            }});
            window.addEventListener('pagehide', flushPending);
            window.sentryOnLoad = function() {{
                // Delivery story (direct captureException from the tracing
                // layer, no console capture) — ADR-036 addendum.
                Sentry.init({{
                    dsn: "{dsn}",
                    release: "{release}",
                    environment: "{environment}",
                    sendDefaultPii: false,
                    tracesSampleRate: 1.0,
                    enableLogs: true,
                    beforeSend: {before_send}
                }});
                Sentry.setTag("layer", "ui");
                try {{
                    // Messages queued before the loader landed (the startup
                    // migration counters run on the first tick): the event
                    // must not be lost because `window.Sentry` was absent.
                    var pending = window.{pending_key} || [];
                    window.{pending_key} = [];
                    for (var i = 0; i < pending.length; i++) {{
                        Sentry.captureMessage(pending[i].msg, {{
                            tags: pending[i].tags,
                            fingerprint: pending[i].fingerprint
                        }});
                    }}
                }} catch (e) {{ /* a queued message must never break init */ }}
            }};
        }})();"#,
        before_send = BEFORE_SEND_FN,
        pending_key = PENDING_MESSAGES_KEY
    )
}
