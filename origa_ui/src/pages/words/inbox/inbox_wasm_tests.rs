//! WASM-only inbox tests: branches that construct or inspect browser
//! objects (`web_sys::File`, `window` properties, `localStorage`).

use super::seam::{InboxSeamGuard, SEAM_FLAG_STORAGE_KEY, SEAM_PROPERTY, register_inbox_seam_with};
use super::{InboxKind, InboxPayload, InboxRoute, route_payload};
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_test::*;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

fn make_file(name: &str, mime: &str) -> web_sys::File {
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::new_with_length(16).into());
    let bag = web_sys::FilePropertyBag::new();
    web_sys::FilePropertyBag::set_type(&bag, mime);
    web_sys::File::new_with_str_sequence_and_options(&parts.into(), name, &bag)
        .expect("File construction must succeed in a browser context")
}

/// Clears the seam opt-in flag so tests never leak the key into each other
/// (wasm-bindgen-test shares one browser session across the suite).
fn set_seam_flag(value: Option<&str>) {
    let window = web_sys::window().expect("window must exist");
    let storage = window
        .local_storage()
        .expect("localStorage must be accessible")
        .expect("storage must be present");
    match value {
        Some(v) => {
            storage.set_item(SEAM_FLAG_STORAGE_KEY, v).ok();
        },
        None => {
            storage.remove_item(SEAM_FLAG_STORAGE_KEY).ok();
        },
    };
}

fn dummy_closure() -> Closure<dyn Fn(JsValue)> {
    Closure::wrap(Box::new(|_: JsValue| {}) as Box<dyn Fn(JsValue)>)
}

fn seam_property_value() -> JsValue {
    let window = web_sys::window().expect("window must exist");
    js_sys::Reflect::get(&window.into(), &JsValue::from_str(SEAM_PROPERTY))
        .expect("property read must not throw")
}

#[wasm_bindgen_test]
fn file_payload_routes_by_class() {
    let image = route_payload(InboxPayload {
        kind: InboxKind::File(make_file("homework.jpg", "image/jpeg")),
    });
    assert!(matches!(image, InboxRoute::OcrFile(_)));

    let audio = route_payload(InboxPayload {
        kind: InboxKind::File(make_file("lesson.m4a", "audio/mp4")),
    });
    assert!(matches!(audio, InboxRoute::SttFile(_)));

    let unsupported = route_payload(InboxPayload {
        kind: InboxKind::File(make_file("archive.zip", "application/zip")),
    });
    match unsupported {
        InboxRoute::Unsupported { mime, name } => {
            assert_eq!(mime, "application/zip");
            assert_eq!(name, "archive.zip");
        },
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

#[wasm_bindgen_test]
fn seam_registration_requires_the_opt_in_flag() {
    // Without the flag: no guard, and — critically — no window property a
    // page script could call.
    set_seam_flag(None);
    let registered = register_inbox_seam_with(dummy_closure());
    assert!(
        registered.is_none(),
        "seam must stay dormant without the flag"
    );
    assert!(
        seam_property_value().is_undefined(),
        "property must stay absent"
    );

    // With the exact opt-in value: the property appears.
    set_seam_flag(Some("1"));
    let guard: Option<InboxSeamGuard> = register_inbox_seam_with(dummy_closure());
    assert!(guard.is_some(), "seam must register with the opt-in flag");
    assert!(
        !seam_property_value().is_undefined(),
        "property must be registered"
    );

    // Dropping the guard removes the property (dispose discipline).
    drop(guard);
    assert!(
        seam_property_value().is_undefined(),
        "property must be removed on drop"
    );
    set_seam_flag(None);
}

/// #2647 slice 3: the inbox cancel button is the Default variant with a
/// 1px frame (not Ghost) and dispatches the cancel callback.
#[wasm_bindgen_test]
async fn inbox_cancel_button_is_default_not_ghost() {
    use leptos::prelude::*;
    use leptos::task::tick;
    use wasm_bindgen::JsCast;

    let wrapper = crate::test_support::create_wrapper();
    let (set_cancelled, get_cancelled) = crate::test_support::shared_cell::<RwSignal<bool>>();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        let cancelled = RwSignal::new(false);
        set_cancelled.set(Some(cancelled));
        let inbox = super::InboxSignals::new();
        view! {
            <super::view::InboxStageView
                inbox=inbox
                on_cancel=Callback::new(move |()| cancelled.set(true))
                on_open_manually=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    let cancelled = get_cancelled.get().expect("captured cancelled signal");
    tick().await;

    let cancel = wrapper
        .query_selector("[data-testid=\"words-inbox-cancel-btn\"]")
        .expect("query ok")
        .expect("generic-progress inbox must render its cancel button");
    let class = cancel.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("btn"),
        "inbox cancel must be a btn; got: {class}"
    );
    for forbidden in ["btn-ghost", "btn-filled", "btn-olive", "btn-error"] {
        assert!(
            !class.contains(forbidden),
            "inbox cancel must be Default, not {forbidden}; got: {class}"
        );
    }

    cancel
        .dyn_into::<web_sys::HtmlElement>()
        .expect("button element")
        .click();
    tick().await;
    assert!(cancelled.get(), "cancel must dispatch the callback");
}
