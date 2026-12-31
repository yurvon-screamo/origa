//! Unified access to Tauri v2 JS API (`window.__TAURI__`).
//!
//! All Tauri platform detection and JS API access should go through this module.
//! No other file should use `js_sys::Reflect::get(...("__TAURI__"))` directly.

use js_sys::{Function, Object, Promise, Reflect};
use leptos::task::spawn_local;
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::window;

/// Returns `true` if running inside a Tauri WebView (desktop or mobile).
pub fn is_tauri() -> bool {
    tauri_object().is_some()
}

/// Returns `true` on iOS (iPhone/iPad/iPod WKWebView).
///
/// Uses `navigator.platform` first, then userAgent. LIMITATION (see
/// `classify_device` in `pages/onboarding/telemetry.rs`): an iPad in the
/// default desktop mode (iPadOS 13+) reports BOTH "MacIntel" platform and a
/// Macintosh UA, so `is_ios()` misses it — only iPads explicitly requesting
/// the mobile site (or Safari's "Request Mobile Website") are detected.
pub fn is_ios() -> bool {
    window().is_some_and(|w| {
        let nav = w.navigator();
        if let Ok(platform) = nav.platform() {
            if platform.contains("iPhone") || platform.contains("iPad") || platform.contains("iPod")
            {
                return true;
            }
        }
        nav.user_agent()
            .is_ok_and(|ua| ua.contains("iPhone") || ua.contains("iPad") || ua.contains("iPod"))
    })
}

/// Returns `true` on Apple platforms (iOS or macOS).
///
/// macOS detection: `navigator.platform` returns "MacIntel" on Intel Macs and
/// on Apple-silicon browsers that report desktop platform; iPads requesting
/// desktop sites also say "MacIntel", which `is_ios()` disambiguates first.
pub fn is_apple() -> bool {
    is_ios()
        || window().is_some_and(|w| {
            w.navigator()
                .platform()
                .is_ok_and(|platform| platform.contains("Mac"))
        })
}

/// Returns the `window.__TAURI__` object if available.
pub fn tauri_object() -> Option<Object> {
    window()
        .and_then(|w| Reflect::get(&w, &JsValue::from_str("__TAURI__")).ok())
        .and_then(|v| {
            if v.is_undefined() || v.is_null() {
                None
            } else {
                v.dyn_into::<Object>().ok()
            }
        })
}

/// Extracts the deep-link URL from a `deep-link://new-url` event.
///
/// Wire contract (tauri-plugin-deep-link 2.4.7): the plugin emits
/// `emit("deep-link://new-url", vec![url])`, so the JS event payload is a
/// JSON array of strings and the URL is `payload[0]` — the same shape its
/// own guest-js hands to `onOpenUrl` handlers. The per-site readers this
/// helper replaced parsed `event.url`, a field that does not exist, so the
/// warm path of every listener on this channel was silently dead (#408: on
/// a warm deep link the Android smoke OCR selftest never reported its
/// marker and the job timed out).
///
/// Why not the host re-emit `deep-link-received` (plain string payload,
/// delivery proven in the red runs)? That channel is oauth's — it carries
/// every `origa://` URL through a mediator whose payload is not ours to
/// pin — and anchoring to the upstream plugin channel keeps this contract
/// checkable against the plugin's own guest-js. A plugin bump that changes
/// the payload shape now trips the wasm contract test below instead of
/// silently re-deadening the warm paths.
pub fn deep_link_url_from_event(event: &JsValue) -> Option<String> {
    let payload = Reflect::get(event, &JsValue::from_str("payload")).ok()?;
    let urls = payload.dyn_into::<js_sys::Array>().ok()?;
    urls.at(0).as_string()
}

/// Returns `window.__TAURI__.core.invoke` function if available.
///
/// Used to call Tauri commands from WASM.
pub fn invoke_fn() -> Option<Function> {
    let obj = tauri_object()?;
    let core = Reflect::get(&obj, &JsValue::from_str("core")).ok()?;
    Reflect::get(&core, &JsValue::from_str("invoke"))
        .ok()
        .and_then(|v| v.dyn_into::<Function>().ok())
}

/// Returns `window.__TAURI__.event.listen` function if available.
///
/// Used to register event listeners from WASM.
pub fn event_listen_fn() -> Option<Function> {
    let obj = tauri_object()?;
    let event = Reflect::get(&obj, &JsValue::from_str("event")).ok()?;
    Reflect::get(&event, &JsValue::from_str("listen"))
        .ok()
        .and_then(|v| v.dyn_into::<Function>().ok())
}

/// Returns `window.__TAURI__.opener.openUrl` function if available.
///
/// Used to open URLs in the system browser from Tauri.
pub fn opener_open_url_fn() -> Option<Function> {
    let obj = tauri_object()?;
    let opener = Reflect::get(&obj, &JsValue::from_str("opener")).ok()?;
    Reflect::get(&opener, &JsValue::from_str("openUrl"))
        .ok()
        .and_then(|v| v.dyn_into::<Function>().ok())
}

/// Opens `url` in the system browser (Tauri) or navigates the current tab
/// (browser). Canonical implementation shared by every call site that needs to
/// leave the WebView — legal-document links, OAuth provider redirect, etc.
///
/// Tauri path: `opener.openUrl` returns a Promise on Tauri v2 (mobile +
/// desktop). The synchronous `call1` only catches construction-time
/// exceptions; async rejections (capability scope mismatch, browser-launch
/// failure on Android) are handled by awaiting the Promise and falling back to
/// `window.open` on rejection. This mirrors the historic OAuth fix for the
/// "button does nothing on Android" symptom.
///
/// Browser path: `location.href = url` navigates the current tab.
pub fn open_url_external(url: &str) {
    let Some(window) = window() else {
        return;
    };

    if !is_tauri() {
        let _ = window.location().set_href(url);
        return;
    }

    let Some(open_url_fn) = opener_open_url_fn() else {
        let _ = window.open_with_url_and_target(url, "_blank");
        return;
    };

    match open_url_fn.call1(&JsValue::UNDEFINED, &JsValue::from_str(url)) {
        Ok(value) => {
            if let Ok(promise) = value.dyn_into::<Promise>() {
                let url_owned = url.to_string();
                spawn_local(async move {
                    if JsFuture::from(promise).await.is_err()
                        && let Some(w) = web_sys::window()
                    {
                        let _ = w.open_with_url_and_target(&url_owned, "_blank");
                    }
                });
            }
        },
        Err(_) => {
            let _ = window.open_with_url_and_target(url, "_blank");
        },
    }
}

/// Reload the current Tauri WebView.
///
/// Primary path: `window.__TAURI__.webview.getCurrentWebview().reload()`
/// (Tauri v2.4.0+, added in tauri-apps/tauri#12818). This is the native WebView
/// reload and, by design, does not perform a top-level navigation to the origin,
/// so it does not reach the URL-navigation policy that can leak
/// `tauri.localhost` to the system browser on Android.
///
/// Fallback: `window.location.reload()`, used when the native `reload` method is
/// unavailable on the running Tauri version. Combined with `preventDefault()` on
/// the keydown accelerator (see `hooks::keyboard_shortcuts`), this keeps the
/// reload inside the WebView instead of letting the accelerator's default
/// handling run.
///
/// Returns `Err` only if `window` itself is unavailable (effectively never in a
/// browser/WASM context).
pub fn reload_current_webview() -> Result<(), String> {
    let window = window().ok_or("window not available")?;

    if try_native_webview_reload() {
        return Ok(());
    }

    tracing::warn!(
        "Native Tauri WebView reload unavailable; falling back to window.location.reload()"
    );
    window
        .location()
        .reload()
        .map_err(|e| format!("window.location.reload() failed: {e:?}"))
}

/// Attempt `window.__TAURI__.webview.getCurrentWebview().reload()`.
///
/// Returns `false` if any step of the JS property/call chain is unavailable so
/// the caller can fall back. Resilient to Tauri versions that do not expose the
/// `reload` method on the `Webview` instance.
fn try_native_webview_reload() -> bool {
    let obj = match tauri_object() {
        Some(o) => o,
        None => return false,
    };

    let webview_mod = match Reflect::get(&obj, &JsValue::from_str("webview")) {
        Ok(v) if !v.is_undefined() && !v.is_null() => v,
        _ => return false,
    };

    let get_current = match Reflect::get(&webview_mod, &JsValue::from_str("getCurrentWebview")) {
        Ok(v) => match v.dyn_into::<Function>() {
            Ok(f) => f,
            Err(_) => return false,
        },
        Err(_) => return false,
    };

    let webview = match get_current.call0(&JsValue::UNDEFINED) {
        Ok(v) if !v.is_undefined() && !v.is_null() => v,
        _ => return false,
    };

    let reload_fn = match Reflect::get(&webview, &JsValue::from_str("reload")) {
        Ok(v) => match v.dyn_into::<Function>() {
            Ok(f) => f,
            // reload() method absent on this Tauri version → fall back.
            Err(_) => return false,
        },
        Err(_) => return false,
    };

    // reload() is an instance method — call with the webview as `this`.
    reload_fn.call0(&webview).is_ok()
}

/// Calls a Tauri command with the given arguments object and awaits the result.
///
/// `args` must be a JS object whose keys match the command's parameter names
/// (e.g. `{ key: "trailbase_session", value: "{...}" }`). Pass `&JsValue::UNDEFINED`
/// for commands that take no arguments.
///
/// Returns the resolved promise value, or an error string describing the failure.
pub async fn invoke_with_args(command: &str, args: &JsValue) -> Result<JsValue, String> {
    let promise = invoke_promise(command, args)?;
    JsFuture::from(promise)
        .await
        .map_err(|e| format!("invoke('{command}') rejected: {e:?}"))
}

/// Returns the raw JS Promise for a Tauri command invocation, without awaiting.
///
/// Callers that need to race the call against a timeout (see
/// `device_ai::invoke`) use this to keep the promise pending while the race
/// runs; awaiting first (as `invoke_with_args` does) would hand back the
/// resolved value, which is no longer a Promise.
pub fn invoke_promise(command: &str, args: &JsValue) -> Result<js_sys::Promise, String> {
    let invoke = invoke_fn().ok_or_else(|| "Tauri invoke not available".to_string())?;
    let result = invoke
        .call2(&JsValue::UNDEFINED, &JsValue::from_str(command), args)
        .map_err(|e| format!("invoke('{command}') call failed: {e:?}"))?;
    result
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| format!("invoke('{command}') did not return a Promise"))
}

#[cfg(all(target_arch = "wasm32", test))]
mod deep_link_event_tests {
    //! Wire-contract pin for `deep-link://new-url` (bug #408): the plugin's
    //! event payload is a JSON string array and the URL is `payload[0]`. The
    //! #408 regression shipped as `event.url` readers that silently never
    //! matched — this matrix pins the real plugin shape and rejects the dead
    //! shapes, so a payload change (e.g. a plugin bump) trips here instead of
    //! re-deadening the warm deep-link paths.
    #![allow(clippy::unwrap_used, clippy::expect_used)] // helpers of a WASM test module sit outside `#[test]` bodies
    use super::deep_link_url_from_event;
    use wasm_bindgen::JsValue;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn event_with_payload(payload: JsValue) -> JsValue {
        let event = js_sys::Object::new();
        js_sys::Reflect::set(&event, &JsValue::from_str("payload"), &payload)
            .expect("payload set on event object");
        event.into()
    }

    #[wasm_bindgen_test]
    fn plugin_shape_string_array_extracts_first_url() {
        let urls = js_sys::Array::new();
        urls.push(&JsValue::from_str("origa://selftest-ocr"));
        let event = event_with_payload(urls.into());
        assert_eq!(
            deep_link_url_from_event(&event).as_deref(),
            Some("origa://selftest-ocr")
        );
    }

    /// The exact #408 regression shape: URL under `event.url`, no `payload`.
    /// Extraction must keep returning None — it reads the plugin contract,
    /// not the invented field.
    #[wasm_bindgen_test]
    fn legacy_url_field_shape_is_not_matched() {
        let event = js_sys::Object::new();
        js_sys::Reflect::set(
            &event,
            &JsValue::from_str("url"),
            &JsValue::from_str("origa://selftest-ocr"),
        )
        .expect("url set on event object");
        assert_eq!(deep_link_url_from_event(&event.into()), None);
    }

    /// oauth's channel shape (`deep-link-received`): payload is a plain
    /// string, not an array — must not resolve.
    #[wasm_bindgen_test]
    fn string_payload_shape_is_not_matched() {
        let event = event_with_payload(JsValue::from_str("origa://auth/callback?code=x"));
        assert_eq!(deep_link_url_from_event(&event), None);
    }

    #[wasm_bindgen_test]
    fn empty_payload_array_yields_none() {
        let event = event_with_payload(js_sys::Array::new().into());
        assert_eq!(deep_link_url_from_event(&event), None);
    }

    #[wasm_bindgen_test]
    fn missing_payload_field_yields_none() {
        assert_eq!(
            deep_link_url_from_event(&js_sys::Object::new().into()),
            None
        );
    }
}
