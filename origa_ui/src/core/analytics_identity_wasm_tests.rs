//! Pins of the app-level identity effect (uwuwu#3140): the signed-in
//! user is identified with the opaque account id and the three session
//! data keys, a repeated write of the same (id, level, locale) does not
//! re-send, a language change re-sends, and a logout after a sent identify
//! reloads the document exactly once. The Tauri WebView reload is
//! replaced by a counting stub, so the test page itself is never reloaded.

#![cfg(all(target_arch = "wasm32", test))]

use crate::core::analytics_identity::install_identity_effect;
use crate::i18n::Locale;
use crate::store::AuthStore;
use crate::test_support::{create_wrapper, mount_to_wrapper, reset_umami_globals};
use leptos::prelude::*;
use leptos::task::tick;
use origa::domain::{NativeLanguage, User};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

/// Spy tracker plus a counting `__TAURI__.webview.getCurrentWebview().reload`.
fn install_spies(window: &web_sys::Window) {
    js_sys::Function::new_no_args(
        r#"
        window.__identity_test = { calls: [], reloads: 0 };
        window.__TAURI__ = { webview: { getCurrentWebview: function () {
            return { reload: function () { window.__identity_test.reloads += 1; } };
        } } };
        var record = function (method) {
            return function (key, data) {
                window.__identity_test.calls.push({ method: method, receiver: this, key: key, data: data });
            };
        };
        window.umami = { track: record('track'), identify: record('identify') };
        "#,
    )
    .call0(window.as_ref())
    .expect("install the tracker and reload spies");
}

fn field(index: u32, name: &str) -> String {
    let window = web_sys::window().expect("window");
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__identity_test"))
        .expect("spy state")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    let calls = js_sys::Reflect::get(&state, &JsValue::from_str("calls"))
        .expect("calls")
        .dyn_into::<js_sys::Array>()
        .expect("array");
    let value =
        js_sys::Reflect::get(&calls.get(index), &JsValue::from_str(name)).expect("recorded field");
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}

fn call_count() -> u32 {
    let window = web_sys::window().expect("window");
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__identity_test"))
        .expect("spy state")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    js_sys::Reflect::get(&state, &JsValue::from_str("calls"))
        .expect("calls")
        .dyn_into::<js_sys::Array>()
        .expect("array")
        .length()
}

/// Removes the spies on scope exit, panic included: a leftover `__TAURI__`
/// turns `platform_name()` of the next test into a desktop name.
struct SpyGuard;

impl Drop for SpyGuard {
    fn drop(&mut self) {
        let window = web_sys::window().expect("window");
        reset_umami_globals(&window);
        let _ = js_sys::Reflect::delete_property(&window, &JsValue::from_str("__identity_test"));
        let _ = js_sys::Reflect::delete_property(&window, &JsValue::from_str("__TAURI__"));
    }
}

fn reload_count() -> u32 {
    let window = web_sys::window().expect("window");
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__identity_test"))
        .expect("spy state")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    js_sys::Reflect::get(&state, &JsValue::from_str("reloads"))
        .expect("reloads")
        .as_f64()
        .unwrap_or_default() as u32
}

/// Whether the recorded receiver of a call is the `window.umami` object.
fn same_receiver(index: u32) -> bool {
    let window = web_sys::window().expect("window");
    let call = call_record(index);
    let receiver = js_sys::Reflect::get(&call, &JsValue::from_str("receiver")).expect("receiver");
    let umami = js_sys::Reflect::get(&window, &JsValue::from_str("umami")).expect("umami");
    receiver == umami
}

/// The recorded call `index` of the spy log.
fn call_record(index: u32) -> js_sys::Object {
    let window = web_sys::window().expect("window");
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__identity_test"))
        .expect("spy state")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    let calls = js_sys::Reflect::get(&state, &JsValue::from_str("calls"))
        .expect("calls")
        .dyn_into::<js_sys::Array>()
        .expect("array");
    calls.get(index).dyn_into().expect("call record")
}

fn data_value(index: u32, key: &str) -> String {
    let window = web_sys::window().expect("window");
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__identity_test"))
        .expect("spy state")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    let calls = js_sys::Reflect::get(&state, &JsValue::from_str("calls"))
        .expect("calls")
        .dyn_into::<js_sys::Array>()
        .expect("array");
    let data = js_sys::Reflect::get(&calls.get(index), &JsValue::from_str("data"))
        .expect("data")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    let value = js_sys::Reflect::get(&data, &JsValue::from_str(key)).expect("key");
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}

fn data_keys(index: u32) -> Vec<String> {
    let window = web_sys::window().expect("window");
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__identity_test"))
        .expect("spy state")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    let calls = js_sys::Reflect::get(&state, &JsValue::from_str("calls"))
        .expect("calls")
        .dyn_into::<js_sys::Array>()
        .expect("array");
    let data = js_sys::Reflect::get(&calls.get(index), &JsValue::from_str("data"))
        .expect("data")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    js_sys::Object::keys(&data)
        .iter()
        .map(|k| k.as_string().expect("string key"))
        .collect()
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn identity_effect_identifies_the_user_and_reloads_once_on_logout() {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_globals(&window);
    install_spies(&window);
    let _guard = SpyGuard;

    let handles = StoredValue::new(None::<(AuthStore, leptos_i18n::I18nContext<Locale>)>);
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, move || {
        let i18n = leptos_i18n::context::init_i18n_context::<Locale>();
        provide_context(i18n);
        let auth = AuthStore::new();
        install_identity_effect(auth.clone(), i18n);
        handles.set_value(Some((auth.clone(), i18n)));
        view! { <div></div> }.into_any()
    });
    tick().await;
    let (auth, i18n) = handles.get_value().expect("handles");
    i18n.set_locale(Locale::ru);

    // An anonymous document sends nothing and never reloads.
    tick().await;
    assert_eq!(call_count(), 0, "an anonymous document does not identify");
    assert_eq!(reload_count(), 0);

    // Login: one identify with the account id and the three session keys.
    let user = User::new(
        "identity@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    auth.user.set(Some(user.clone()));
    tick().await;
    assert_eq!(call_count(), 1);
    assert_eq!(field(0, "method"), "identify");
    assert_eq!(field(0, "key"), user.id().to_string());
    assert!(same_receiver(0), "the receiver is the tracker object");
    assert_eq!(data_keys(0), ["locale", "jlpt", "platform"]);
    assert_eq!(data_value(0, "locale"), "ru");
    assert_eq!(data_value(0, "jlpt"), "N5", "the domain's current level");
    assert!(!format!("{} {}", field(0, "key"), field(0, "data")).contains('@'));
    assert_eq!(reload_count(), 0);

    // The session refresh after login writes the same user again.
    auth.user.set(Some(user.clone()));
    tick().await;
    assert_eq!(
        call_count(),
        1,
        "the same (id, level, locale) is not re-sent"
    );

    // The interface language changed.
    i18n.set_locale(Locale::en);
    tick().await;
    assert_eq!(call_count(), 2, "a language change re-sends the identify");
    assert_eq!(field(1, "key"), user.id().to_string());
    assert_eq!(data_value(1, "locale"), "en");

    // Logout after a sent identify: the document reloads, exactly once.
    auth.user.set(None);
    tick().await;
    assert_eq!(call_count(), 2, "the logout itself sends nothing");
    assert_eq!(
        reload_count(),
        1,
        "a logout reloads the identified document"
    );

    // A second anonymous write does not reload again.
    auth.user.set(None);
    tick().await;
    assert_eq!(
        reload_count(),
        1,
        "the reload flag clears after the first read"
    );

    drop(_guard);
}
