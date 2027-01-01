//! Part of `sentry.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
/// Drops the trailing `:<line>[:<col>]` and the crate prefix of a path.
pub(crate) fn strip_line(path: &str) -> String {
    let mut path = path;
    while let Some((head, tail)) = path.rsplit_once(':') {
        if tail.is_empty() || !tail.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        path = head;
    }
    if let Some(rest) = path.strip_prefix("origa_ui/") {
        return rest.to_owned();
    }
    // An absolute checkout path (`/home/<user>/…/origa_ui/src/…`) normalizes
    // to the same key as the relative one.
    if let Some((_, rest)) = path.split_once("/origa_ui/src/") {
        return format!("src/{rest}");
    }
    // A dependency panic carries the registry path of the build machine
    // (`~/.cargo/registry/src/<index>/<crate>-<version>/src/<file>`): the
    // group key must not depend on the machine, so it becomes
    // `<crate>/<file>` with the version dropped.
    if let Some((_, tail)) = path.split_once("/registry/src/") {
        if let Some((_, crate_dir)) = tail.split_once('/') {
            if let Some((crate_ver, rel)) = crate_dir.split_once('/') {
                if let Some(file) = rel.strip_prefix("src/") {
                    return format!("{}/{}", crate_name(crate_ver), file);
                }
            }
        }
    }
    path.to_owned()
}
/// Forward a message to Sentry as a captured exception.
///
/// Two callers: the panic hook (every WASM panic) and the
/// `tracing_console` layer (every routed `error!` event).
///
/// **Must never panic itself**: this is called from the panic hook on every
/// WASM panic, including the path where Sentry is disabled (no loader
/// injected, `window.Sentry` is `undefined`). Defensive on every JS call —
/// any failure is silently dropped so the downstream console hook still runs.
///
/// Two things are critical here:
///
/// 1. **Wrap in `new Error(msg)`** — Sentry groups events by stack trace.
///    Passing a bare string collapses every panic into a single issue group
///    in the dashboard, making them indistinguishable. `js_sys::Error::new`
///    captures a synthetic JS stack at this call site. That stack is the
///    same for every event, so the grouping is carried by the explicit
///    `fingerprint` option ([`event_fingerprint`]), not by the stack.
///
/// 2. **Call `Sentry.flush(2000)`** — `captureException` only queues the
///    event; the actual HTTP POST to the ingest endpoint happens on the next
///    event-loop tick. After `panic = "abort"` fires the WASM `unreachable`
///    trap, the JS runtime stays alive but the running async task is dead.
///    Without an explicit flush the queued event may sit in the SDK buffer
///    indefinitely. `flush` returns a Promise — we fire it without awaiting
///    (the panic hook is synchronous), but calling it starts the send
///    immediately.
pub fn capture_exception(msg: &str) {
    let Ok(sentry_obj) = sentry_global() else {
        return;
    };
    if sentry_obj.is_undefined() || sentry_obj.is_null() {
        return;
    }

    // Wrap in a real Error so Sentry has a stacktrace for grouping.
    let error = js_sys::Error::new(msg);

    let Ok(capture) = Reflect::get(&sentry_obj, &"captureException".into()) else {
        return;
    };
    let Some(capture_fn) = capture.dyn_ref::<js_sys::Function>() else {
        return;
    };
    let options = js_sys::Object::new();
    let _ = Reflect::set(
        &options,
        &JsValue::from_str("fingerprint"),
        &fingerprint_value(&event_fingerprint(msg)),
    );
    let _ = capture_fn.call2(&sentry_obj, &error, &options);

    // Force the SDK to send the queued event immediately. Without this the
    // event may never leave the buffer if the WASM trap cascades.
    if let Ok(flush) = Reflect::get(&sentry_obj, &"flush".into()) {
        if let Some(flush_fn) = flush.dyn_ref::<js_sys::Function>() {
            let _ = flush_fn.call1(&sentry_obj, &JsValue::from_f64(2000.0));
        }
    }
}
/// Keeps an event until the Sentry loader finishes; `sentryOnLoad` drains
/// [`PENDING_MESSAGES_KEY`]. A missing window (SSR, tests) drops it.
pub(crate) fn queue_message(msg: &str, tags: &[(&str, &str)]) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let key = JsValue::from_str(PENDING_MESSAGES_KEY);
    let queue = match Reflect::get(&window, &key) {
        Ok(value) if value.is_array() => value,
        _ => {
            let array = js_sys::Array::new();
            if Reflect::set(&window, &key, &array).is_err() {
                return;
            }
            array.into()
        },
    };
    let Some(array) = queue.dyn_ref::<js_sys::Array>() else {
        return;
    };
    let entry = js_sys::Object::new();
    let _ = Reflect::set(&entry, &JsValue::from_str("msg"), &JsValue::from_str(msg));
    let _ = Reflect::set(&entry, &JsValue::from_str("tags"), &tags_object(tags));
    let _ = Reflect::set(
        &entry,
        &JsValue::from_str("fingerprint"),
        &message_fingerprint(msg),
    );
    array.push(&entry);
}
/// Create and append a `<script src=url crossorigin data-lazy=no>` element to
/// `<head>`.
///
/// `data-lazy="no"` forces the loader to fetch the full SDK immediately (on the
/// next event-loop tick) instead of waiting for the first error. This is
/// required for performance monitoring: BrowserTracing must be active *before*
/// the app's `fetch` calls to capture them as transactions. Without it, the
/// loader only downloads the SDK when an error occurs — by which point the
/// dictionary-loading `fetch` requests have already happened uninstrumented.
pub(crate) fn inject_script(
    document: &Document,
    head: &web_sys::HtmlHeadElement,
    url: &str,
) -> Result<(), JsValue> {
    let script: Element = document.create_element("script")?;
    script.set_attribute("src", url)?;
    script.set_attribute("crossorigin", "anonymous")?;
    script.set_attribute("data-lazy", "no")?;
    head.append_child(&script)?;
    Ok(())
}
