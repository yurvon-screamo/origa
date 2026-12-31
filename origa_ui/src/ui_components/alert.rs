use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum AlertType {
    #[default]
    Info,

    Success,
    Warning,
    Error,
}

#[component]
pub fn Alert(
    #[prop(optional, into)] alert_type: Signal<AlertType>,
    #[prop(optional, into)] title: Signal<String>,
    #[prop(optional, into)] message: Signal<String>,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    view! {
        <div
            class=move || {
                let alert_class = match alert_type.get() {
                    AlertType::Info => "alert-info",
                    AlertType::Success => "alert-success",
                    AlertType::Warning => "alert-warning",
                    AlertType::Error => "alert-error",
                };
                format!("alert {} {}", alert_class, class.get())
            }
            data-testid=test_id_val
        >
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                {move || match alert_type.get() {
                    AlertType::Success => view! {
                        <path d="M20 6L9 17l-5-5" />
                    }.into_any(),
                    AlertType::Warning => view! {
                        <path d="M12 9v4m0 4h.01M12 3l9 18H3L12 3z" />
                    }.into_any(),
                    AlertType::Error => view! {
                        <><circle cx="12" cy="12" r="10" />
                        <path d="M15 9l-6 6m0-6l6 6" /></>
                    }.into_any(),
                    AlertType::Info => view! {
                        <><circle cx="12" cy="12" r="10" />
                        <path d="M12 16v-4m0-4h.01" /></>
                    }.into_any(),
                }}
            </svg>
            <div>
                <p class="alert-title">{move || title.get()}</p>
                <p class="alert-message">{move || message.get()}</p>
            </div>
        </div>
    }
}

#[cfg(all(target_arch = "wasm32", test))]
mod long_message_wasm_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)] // helpers of a WASM test module sit outside `#[test]` bodies
    use super::*;
    use crate::test_support::{create_wrapper, inject_app_stylesheet, mount_with_i18n};
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    /// The error text from the owner's Apple sign-in screenshot (uwuwu#3081):
    /// the only unbreakable run is the `com.apple.…` identifier.
    const APPLE_SIGN_IN_ERROR: &str = concat!(
        "Не удалось открыть окно входа: invoke('plugin:aswebauthsignin_in_with_apple') ",
        "rejected: JsValue(\"apple sign-in failed (code 1000): The operation couldn't be ",
        "completed. (com.apple.AuthenticationServices.AuthorizationError error 1000.) ",
        "(check that the installed build embeds the Sign in with Apple entitlement and ",
        "the device is signed into iCloud)\")"
    );

    fn computed(element: &web_sys::Element, property: &str) -> String {
        web_sys::window()
            .expect("window in browser test")
            .get_computed_style(element)
            .expect("getComputedStyle resolves")
            .expect("element has a computed style")
            .get_property_value(property)
            .expect("value is a string")
    }

    fn assert_fits(element: &web_sys::Element, what: &str) {
        assert!(
            element.scroll_width() <= element.client_width() + 1,
            "{what}: content {}px wider than the box {}px",
            element.scroll_width(),
            element.client_width()
        );
    }

    fn check(width_px: u32, message: String) {
        // The harness mounts into bare HTML: inject the shipped stylesheet.
        inject_app_stylesheet();
        let wrapper = create_wrapper();
        wrapper
            .set_attribute("style", &format!("width: {width_px}px"))
            .expect("wrapper width set");
        mount_with_i18n(&wrapper, move || {
            view! {
                <Alert
                    test_id=Signal::derive(|| "alert-long".to_string())
                    message=Signal::derive(move || message.clone())
                />
            }
            .into_any()
        });

        let alert = wrapper
            .query_selector("[data-testid=alert-long]")
            .expect("query")
            .expect("alert is mounted");
        let column = alert
            .query_selector("div:last-child")
            .expect("query")
            .expect("text column is mounted");
        assert_eq!(
            computed(&alert, "display"),
            "flex",
            "stylesheet not applied"
        );
        assert_fits(&alert, "alert");
        assert_fits(&column, "text column");
    }

    /// R1 (uwuwu#3081): an unbreakable token must wrap inside the alert box.
    #[wasm_bindgen_test]
    fn unbreakable_token_stays_inside_the_box() {
        for width_px in [320, 390] {
            check(width_px, "x".repeat(300));
            check(width_px, APPLE_SIGN_IN_ERROR.to_string());
        }
    }

    /// R2: an ordinary short sentence keeps its layout.
    #[wasm_bindgen_test]
    fn short_sentence_stays_inside_the_box() {
        for width_px in [320, 390] {
            check(
                width_px,
                "Не удалось войти. Попробуйте ещё раз.".to_string(),
            );
        }
    }
}
