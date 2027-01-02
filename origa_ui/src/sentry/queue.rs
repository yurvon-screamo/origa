//! Sending events to the loaded Sentry SDK, and queueing the ones
//! captured before the loader lands (drained by `sentryOnLoad`).

use js_sys::Reflect;
use wasm_bindgen::{JsCast, JsValue};

use super::fingerprint::event_fingerprint;

/// Window field holding events captured before the SDK is ready.
pub(super) const PENDING_MESSAGES_KEY: &str = "__pendingSentryMessages";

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

/// Send a non-exception message event (a metric-style breadcrumb: counters
/// of a startup migration). Tags keep one event name as one issue — the
/// counters are the tag values, not the message text. While the loader has
/// not produced `window.Sentry` yet, the event is queued and delivered from
/// `sentryOnLoad`; only a disabled Sentry drops it.
pub fn capture_message(msg: &str, tags: &[(&str, &str)]) {
    let Ok(sentry_obj) = sentry_global() else {
        return;
    };
    if sentry_obj.is_undefined() || sentry_obj.is_null() {
        // The loader is injected asynchronously; a startup migration can
        // fire first. Queue the event and let `sentryOnLoad` deliver it.
        queue_message(msg, tags);
        return;
    }
    let Ok(capture) = Reflect::get(&sentry_obj, &"captureMessage".into()) else {
        return;
    };
    let Some(capture_fn) = capture.dyn_ref::<js_sys::Function>() else {
        return;
    };
    let options = js_sys::Object::new();
    let _ = Reflect::set(&options, &JsValue::from_str("tags"), &tags_object(tags));
    let _ = Reflect::set(
        &options,
        &JsValue::from_str("fingerprint"),
        &message_fingerprint(msg),
    );
    let _ = capture_fn.call2(&sentry_obj, &JsValue::from_str(msg), &options);
}

/// The fingerprint of a `capture_message` event: its name. The counters are
/// tag values, so the name is the stable class.
fn message_fingerprint(msg: &str) -> JsValue {
    fingerprint_value(&["ui".to_owned(), msg.to_owned()])
}

fn fingerprint_value(parts: &[String]) -> JsValue {
    let array = js_sys::Array::new();
    for part in parts {
        array.push(&JsValue::from_str(part));
    }
    array.into()
}

/// Builds the JS tags object shared by a direct capture and a queued one.
fn tags_object(tags: &[(&str, &str)]) -> js_sys::Object {
    let tag_object = js_sys::Object::new();
    for (key, value) in tags {
        let _ = Reflect::set(
            &tag_object,
            &JsValue::from_str(key),
            &JsValue::from_str(value),
        );
    }
    tag_object
}

/// Keeps an event until the Sentry loader finishes; `sentryOnLoad` drains
/// [`PENDING_MESSAGES_KEY`]. A missing window (SSR, tests) drops it.
fn queue_message(msg: &str, tags: &[(&str, &str)]) {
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

/// Read `window.Sentry`. Returns `Err` only if `window` itself is missing;
/// the returned value may still be `undefined` when the loader has not yet
/// loaded (or was never injected).
pub(super) fn sentry_global() -> Result<JsValue, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from("no window"))?;
    Reflect::get(&window.into(), &"Sentry".into())
}
