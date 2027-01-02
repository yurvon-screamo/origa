//! Pins of the app-level identity effect (uwuwu#3140): the signed-in
//! user is identified with the opaque account id and the three session
//! data keys, a repeated write of the same (id, level, locale) does not
//! re-send, a language change re-sends, and a logout after a sent identify
//! reloads the document exactly once. The Tauri WebView reload is
//! replaced by a counting stub, so the test page itself is never reloaded.

#![allow(clippy::unwrap_used, clippy::expect_used)] // WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
#![cfg(all(target_arch = "wasm32", test))]

use crate::core::analytics_identity::install_identity_effect;
use crate::i18n::Locale;
use crate::store::AuthStore;
use crate::test_support::{
    create_wrapper, mount_to_wrapper, reset_umami_globals, settle_locale, wait_until,
};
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

/// One field of the recorded call `index` in the spy log.
fn call_field(index: u32, name: &str) -> JsValue {
    let window = web_sys::window().expect("window");
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__identity_test"))
        .expect("spy state")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    let calls = js_sys::Reflect::get(&state, &JsValue::from_str("calls"))
        .expect("calls")
        .dyn_into::<js_sys::Array>()
        .expect("array");
    js_sys::Reflect::get(&calls.get(index), &JsValue::from_str(name)).expect("recorded field")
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

fn data_keys(index: u32) -> Vec<String> {
    let data = call_field(index, "data")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    js_sys::Object::keys(&data)
        .iter()
        .map(|k| k.as_string().expect("string key"))
        .collect()
}

fn data_value(index: u32, key: &str) -> String {
    let data = call_field(index, "data")
        .dyn_into::<js_sys::Object>()
        .expect("object");
    let value = js_sys::Reflect::get(&data, &JsValue::from_str(key)).expect("key");
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}

/// Whether the recorded receiver of a call is the `window.umami` object.
fn same_receiver(index: u32) -> bool {
    let window = web_sys::window().expect("window");
    let umami = js_sys::Reflect::get(&window, &JsValue::from_str("umami")).expect("umami");
    call_field(index, "receiver") == umami
}

fn signed_in_user() -> User {
    User::new(
        "identity@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    )
}

/// The effect mounted on a fresh spy tracker in an RU document. The
/// guard rides inside the fixture, so a panicking assertion still
/// removes the spies.
struct Fixture {
    auth: AuthStore,
    i18n: leptos_i18n::I18nContext<Locale>,
    /// The locale the context settled to after mount (cookie/navigator
    /// sync races the initial `set_locale`, so pins compare against the
    /// settled value rather than an assumed one).
    locale: Locale,
    _guard: SpyGuard,
}

/// The i18n context reads its initial locale from a cookie a previous
/// test in this page may have set to another language; clearing the
/// cookie jar makes the mount deterministic.
fn clear_cookies(window: &web_sys::Window) {
    js_sys::Function::new_no_args(
        "for (const part of document.cookie.split(';')) { \
            const name = part.split('=')[0].trim(); \
            if (name) document.cookie = name + '=;expires=Thu, 01 Jan 1970 00:00:00 GMT;path=/'; \
        }",
    )
    .call0(window.as_ref())
    .expect("clear cookies");
}

async fn mount_effect() -> Fixture {
    let window = web_sys::window().expect("window in browser test");
    reset_umami_globals(&window);
    clear_cookies(&window);
    install_spies(&window);
    let guard = SpyGuard;

    let handles = StoredValue::new(None::<(AuthStore, leptos_i18n::I18nContext<Locale>)>);
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, move || {
        let i18n = leptos_i18n::context::init_i18n_context::<Locale>();
        provide_context(i18n);
        let auth = AuthStore::new();
        install_identity_effect(auth.clone(), i18n);
        handles.set_value(Some((auth, i18n)));
        view! { <div></div> }.into_any()
    });
    let (auth, i18n) = handles.get_value().expect("handles captured at mount");
    i18n.set_locale(Locale::ru);
    let locale = settle_locale(&i18n).await;
    Fixture {
        auth,
        i18n,
        locale,
        _guard: guard,
    }
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn anonymous_document_sends_nothing_and_never_reloads() {
    let fx = mount_effect().await;
    tick().await;
    assert_eq!(call_count(), 0, "an anonymous document does not identify");
    assert_eq!(reload_count(), 0);

    fx.auth.user.set(None);
    tick().await;
    assert_eq!(reload_count(), 0, "no identify was sent, so no reload");
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn login_identifies_once_with_id_and_session_data() {
    let fx = mount_effect().await;
    let user = signed_in_user();

    fx.auth.user.set(Some(user.clone()));
    tick().await;

    assert_eq!(call_count(), 1);
    assert_eq!(
        call_field(0, "method").as_string().expect("method"),
        "identify"
    );
    assert_eq!(
        call_field(0, "key").as_string().expect("key"),
        user.id().to_string()
    );
    assert!(same_receiver(0), "the receiver is the tracker object");
    assert_eq!(data_keys(0), ["locale", "jlpt", "step", "platform"]);
    assert_eq!(
        data_value(0, "locale"),
        crate::i18n::locale_code(&fx.locale),
        "session locale is the settled interface locale"
    );
    assert_eq!(data_value(0, "jlpt"), "N5", "the domain's current level");
    assert_eq!(data_value(0, "step"), "A1-1", "the Origa step (uwuwu#3164)");
    assert_eq!(
        data_value(0, "platform"),
        crate::core::platform::platform_name(),
        "platform is what platform_name() reports in this shell (the \
         reload stub makes it a Tauri-shaped document)"
    );
    assert!(
        !format!("{} {}", user.id(), data_value(0, "locale")).contains('@'),
        "no email in the identify"
    );
    assert_eq!(reload_count(), 0);
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn repeated_user_write_does_not_resend_identify() {
    let fx = mount_effect().await;
    let user = signed_in_user();

    fx.auth.user.set(Some(user.clone()));
    tick().await;
    assert_eq!(call_count(), 1);

    // The session refresh right after login writes the same user again.
    fx.auth.user.set(Some(user));
    tick().await;
    assert_eq!(
        call_count(),
        1,
        "the same (id, level, locale) is not re-sent"
    );
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn language_change_resends_identify() {
    let fx = mount_effect().await;
    let user = signed_in_user();

    fx.auth.user.set(Some(user.clone()));
    tick().await;
    assert_eq!(call_count(), 1);
    assert_eq!(
        data_value(0, "locale"),
        crate::i18n::locale_code(&fx.locale)
    );

    // Switch to the other language, whichever the context settled to.
    let other = if fx.locale == Locale::ru {
        Locale::en
    } else {
        Locale::ru
    };
    fx.i18n.set_locale(other);
    assert!(
        wait_until(|| fx.i18n.get_locale_untracked() == other, 100, 20).await,
        "the locale settles to the switched value"
    );
    tick().await;
    assert_eq!(call_count(), 2, "a language change re-sends the identify");
    assert_eq!(
        call_field(1, "key").as_string().expect("key"),
        user.id().to_string()
    );
    assert_eq!(data_value(1, "locale"), crate::i18n::locale_code(&other));
}

#[wasm_bindgen_test::wasm_bindgen_test]
async fn logout_after_identify_reloads_once() {
    let fx = mount_effect().await;

    fx.auth.user.set(Some(signed_in_user()));
    tick().await;
    assert_eq!(call_count(), 1, "the identify went out before the logout");

    fx.auth.user.set(None);
    tick().await;
    assert_eq!(call_count(), 1, "the logout itself sends nothing");
    assert_eq!(
        reload_count(),
        1,
        "a logout reloads the identified document"
    );

    // A second anonymous write does not reload again.
    fx.auth.user.set(None);
    tick().await;
    assert_eq!(
        reload_count(),
        1,
        "the reload flag clears after the first read"
    );
}
