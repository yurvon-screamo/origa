//! WASM render tests for `pages/profile` and `pages/login` components:
//! `legal_card`, `PasswordInput`, `ProfileHeader`, `DangerZoneCard`,
//! `PasswordCard`, `LoginHeader`, validation.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use scraper::{Html, Selector};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::repository::{LoginFailure, OAuthFailure, classify_plugin_error, oauth_failure_message};
use crate::test_support::{create_wrapper, mount_with_i18n, mount_with_stores, shared_cell};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// Profile: legal_card
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn legal_card_wraps_privacy_and_terms_links() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        crate::pages::profile::legal_card::legal_card(Signal::derive(|| "lc1".to_string()))
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"lc1\"]")
        .unwrap()
        .unwrap();
    assert!(
        card.query_selector("[data-testid=\"legal-links-privacy\"]")
            .unwrap()
            .is_some(),
        "privacy link must be embedded"
    );
    assert!(
        card.query_selector("[data-testid=\"legal-links-terms\"]")
            .unwrap()
            .is_some(),
        "terms link must be embedded"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Profile: DangerZoneCard
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn danger_zone_card_actions_dispatch_and_disable_while_pending() {
    let wrapper = create_wrapper();
    let (set_logout, get_logout) = shared_cell::<RwSignal<bool>>();
    let (set_delete, get_delete) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let logged_out = RwSignal::new(false);
        let deleted = RwSignal::new(false);
        set_logout.set(Some(logged_out));
        set_delete.set(Some(deleted));
        view! {
            <crate::pages::profile::danger_zone_card::DangerZoneCard
                on_logout=Callback::new(move |_: leptos::ev::MouseEvent| logged_out.set(true))
                on_delete_account=Callback::new(move |_: leptos::ev::MouseEvent| deleted.set(true))
                is_logging_out=Signal::from(true)
                is_deleting=Signal::from(false)
                test_id="dz1"
            />
        }
        .into_any()
    });
    let logged_out = get_logout.get().expect("captured");
    let _deleted = get_delete.get().expect("captured");
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"dz1\"]")
        .unwrap()
        .unwrap();

    // Logging-out pending → the logout button is disabled, clicks blocked
    let logout_btn = card
        .query_selector("[data-testid=\"profile-logout-btn\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(
        logout_btn.disabled(),
        "pending logout must disable the button"
    );
    logout_btn.click();
    tick().await;
    assert!(!logged_out.get(), "pending logout button must not dispatch");

    // The delete-account button only appears behind a confirm flow; the
    // card must at least render its confirm entry point.
    assert!(
        !card.text_content().unwrap().is_empty(),
        "danger zone copy must render"
    );
}

/// #2647 slices 4 & 6: the delete confirmation carries the Error
/// button variant (no Filled background hack), the confirmation block
/// and the danger zone frame are the black 1px border-dark token — red
/// remains on copy and the Error button only.
#[wasm_bindgen_test]
async fn danger_zone_confirm_is_error_and_frame_is_black() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <crate::pages::profile::danger_zone_card::DangerZoneCard
                on_logout=Callback::new(|_: leptos::ev::MouseEvent| {})
                on_delete_account=Callback::new(|_: leptos::ev::MouseEvent| {})
                is_logging_out=Signal::from(false)
                is_deleting=Signal::from(false)
                test_id="dz2647"
            />
        }
        .into_any()
    });
    tick().await;

    let root = web_sys::window()
        .expect("window")
        .document()
        .expect("document")
        .document_element()
        .expect("html element");
    let root_style = web_sys::window()
        .expect("window")
        .get_computed_style(&root)
        .expect("root style")
        .expect("style present");
    let token = root_style
        .get_property_value("--border-dark")
        .unwrap_or_default();
    let hex = token.trim().trim_start_matches('#');
    assert!(hex.len() >= 6, "token --border-dark: {token:?}");
    let channels = [0, 2, 4].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex channel"));
    let expected = format!("rgb({}, {}, {})", channels[0], channels[1], channels[2]);

    let card = wrapper
        .query_selector("[data-testid=\"dz2647\"]")
        .unwrap()
        .expect("danger zone card renders");
    let window = web_sys::window().expect("window");
    let card_style = window
        .get_computed_style(&card)
        .expect("computed style")
        .expect("style present");
    assert_eq!(
        card_style
            .get_property_value("border-top-width")
            .unwrap_or_default()
            .trim(),
        "1px",
        "danger zone frame must be 1px"
    );
    assert_eq!(
        card_style
            .get_property_value("border-top-color")
            .unwrap_or_default()
            .trim(),
        expected,
        "danger zone frame must use the border-dark token, not error"
    );
    let after = window
        .get_computed_style_with_pseudo_elt(&card, "::after")
        .expect("computed pseudo style")
        .expect("style present");
    assert_eq!(
        after
            .get_property_value("border-top-width")
            .unwrap_or_default()
            .trim(),
        "1px",
        "danger zone offset frame must be 1px"
    );
    assert_eq!(
        after
            .get_property_value("border-top-color")
            .unwrap_or_default()
            .trim(),
        expected,
        "danger zone offset frame must use the border-dark token"
    );

    // The first-level delete button is the entry point, not the delete
    // action: Default, not Error.
    let entry = card
        .query_selector("[data-testid=\"profile-delete-btn\"]")
        .unwrap()
        .expect("delete entry button renders");
    let entry_class = entry.get_attribute("class").unwrap_or_default();
    assert!(
        entry_class.split_whitespace().any(|c| c == "btn"),
        "the first-level delete button must be a btn; got: {entry_class}"
    );
    for forbidden in ["btn-ghost", "btn-filled", "btn-olive", "btn-error"] {
        assert!(
            !entry_class.split_whitespace().any(|c| c == forbidden),
            "the first-level delete button stays Default, not {forbidden}; got: {entry_class}"
        );
    }

    entry
        .dyn_into::<web_sys::HtmlElement>()
        .expect("button element")
        .click();
    tick().await;

    let confirm = card
        .query_selector("[data-testid=\"profile-confirm-delete-btn\"]")
        .unwrap()
        .expect("confirm delete button renders after opening the confirmation");
    let confirm_class = confirm.get_attribute("class").unwrap_or_default();
    assert!(
        confirm_class.contains("btn-error"),
        "delete confirmation must use the Error variant; got: {confirm_class}"
    );
    assert!(
        !confirm_class.contains("bg-[var(--error)]"),
        "delete confirmation must not carry the old Filled background hack; got: {confirm_class}"
    );

    let confirm_box = confirm
        .parent_element()
        .expect("confirm row")
        .parent_element()
        .expect("confirmation block");
    let box_class = confirm_box.get_attribute("class").unwrap_or_default();
    assert!(
        box_class.split_whitespace().any(|c| c == "border")
            && box_class.contains("border-[var(--border-dark)]")
            && !box_class.contains("--error"),
        "confirmation block frame must be 1px border-dark, not error; got: {box_class}"
    );

    let cancel = card
        .query_selector("[data-testid=\"profile-cancel-delete-btn\"]")
        .unwrap()
        .expect("cancel delete button renders");
    let cancel_class = cancel.get_attribute("class").unwrap_or_default();
    assert!(
        cancel_class.split_whitespace().any(|c| c == "btn"),
        "cancel confirmation must be a btn; got: {cancel_class}"
    );
    for forbidden in ["btn-ghost", "btn-filled", "btn-olive", "btn-error"] {
        assert!(
            !cancel_class.split_whitespace().any(|c| c == forbidden),
            "cancel confirmation must be Default, not {forbidden}; got: {cancel_class}"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Profile: PasswordCard
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn password_card_renders_change_password_flow() {
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    crate::test_support::mount_with_stores(&wrapper, |_auth, _connectivity| {
        view! {
            <div>
                <crate::pages::profile::password_card::PasswordCard test_id="pc1" />
                <div data-testid="ref-password-chevron">
                    <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"pc1\"]")
        .unwrap()
        .unwrap();
    assert!(
        !card.text_content().unwrap().is_empty(),
        "password card copy must render"
    );
    // Flow starts collapsed: no password inputs until expanded
    let inputs = card
        .query_selector_all("input[type=\"password\"]")
        .unwrap()
        .length();
    assert_eq!(inputs, 0, "collapsed card shows no password fields");
    let password_chevron = card
        .query_selector("span[aria-hidden=\"true\"] svg")
        .expect("query ok")
        .expect("password card header must render the DisclosureChevron glyph");
    let reference_chevron = wrapper
        .query_selector("[data-testid=\"ref-password-chevron\"] svg")
        .expect("query ok")
        .expect("reference LuChevronDown svg");
    assert_eq!(
        password_chevron.inner_html(),
        reference_chevron.inner_html(),
        "password card header must use the LuChevronDown glyph"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Login: header
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn login_header_renders_title_and_subtitle() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <crate::pages::login::header::LoginHeader test_id="lh1" /> }.into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"lh1\"]")
            .unwrap()
            .is_some(),
        "login header root must render"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"lh1-subtitle\"]")
            .unwrap()
            .is_some(),
        "the localized subtitle must render"
    );
    let logo = wrapper.query_selector("img");
    assert!(
        logo.is_ok_and(|l| l.is_some()),
        "the brand logo must render"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Login: PasswordInput
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn password_input_masks_by_default() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let value = RwSignal::new(String::new());
        view! {
            <crate::pages::login::password_input::PasswordInput value test_id="pi1" />
        }
        .into_any()
    });
    tick().await;

    let input = wrapper
        .query_selector("[data-testid=\"pi1\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert_eq!(input.type_(), "password", "default type must mask");
}

#[wasm_bindgen_test]
async fn password_input_toggle_reveals_text() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let value = RwSignal::new(String::new());
        view! {
            <crate::pages::login::password_input::PasswordInput value test_id="pi2" />
        }
        .into_any()
    });
    tick().await;

    // Act: click the visibility toggle
    wrapper
        .query_selector("[data-testid=\"pi2-toggle\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    // Assert: the input switches to plain text
    let input = wrapper
        .query_selector("[data-testid=\"pi2\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert_eq!(input.type_(), "text", "toggle must reveal the password");
}

// ═══════════════════════════════════════════════════════════════════════
// Login: validation (i18n probe)
// ═══════════════════════════════════════════════════════════════════════

fn validation_probe(email: &str) -> Option<Result<(), String>> {
    let wrapper = create_wrapper();
    let out = std::rc::Rc::new(std::cell::RefCell::new(None));
    let sink = out.clone();
    let email = email.to_string();
    mount_with_i18n(&wrapper, move || {
        *sink.borrow_mut() = Some(crate::pages::login::validation::validate_email(
            &crate::i18n::use_i18n(),
            &email,
        ));
        view! { <div></div> }.into_any()
    });
    out.borrow().clone()
}

#[wasm_bindgen_test]
async fn login_validation_rejects_empty_email() {
    assert!(
        validation_probe("   ").is_some_and(|r| r.is_err()),
        "empty email must be rejected"
    );
}

#[wasm_bindgen_test]
async fn login_validation_rejects_email_without_at() {
    assert!(
        validation_probe("not-an-email").is_some_and(|r| r.is_err()),
        "email without @ must be rejected"
    );
}

#[wasm_bindgen_test]
async fn login_validation_accepts_well_formed_email() {
    assert!(
        validation_probe("rin@example.com").is_some_and(|r| r.is_ok()),
        "well-formed email must pass"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Login: failure → message mapping
// ═══════════════════════════════════════════════════════════════════════

fn failure_message_probe(failure: LoginFailure) -> Option<String> {
    let wrapper = create_wrapper();
    let out = std::rc::Rc::new(std::cell::RefCell::new(None));
    let sink = out.clone();
    mount_with_i18n(&wrapper, move || {
        *sink.borrow_mut() = Some(crate::pages::login::login_failure_message(
            &crate::i18n::use_i18n(),
            failure,
        ));
        view! { <div></div> }.into_any()
    });
    out.borrow().clone()
}

#[wasm_bindgen_test]
async fn invalid_credentials_map_to_the_login_failed_message() {
    let message = failure_message_probe(LoginFailure::InvalidCredentials)
        .expect("probe must produce a message");
    assert!(
        message.contains("Invalid email or password"),
        "wrong credentials must surface the dedicated message, got: {message}"
    );
}

#[wasm_bindgen_test]
async fn network_failures_map_to_the_retry_message() {
    let message =
        failure_message_probe(LoginFailure::Network).expect("probe must produce a message");
    assert!(
        message.contains("Network problem"),
        "a network failure must offer a retry, got: {message}"
    );
}

#[wasm_bindgen_test]
async fn profile_sync_failures_map_to_the_retry_message() {
    let message =
        failure_message_probe(LoginFailure::ProfileSync).expect("probe must produce a message");
    assert!(
        message.contains("Network problem"),
        "a post-login sync failure must offer a retry, not blame credentials, got: {message}"
    );
}

fn oauth_failure_message_probe(failure: OAuthFailure) -> Option<String> {
    let wrapper = create_wrapper();
    let out = std::rc::Rc::new(std::cell::RefCell::new(None));
    let sink = out.clone();
    mount_with_i18n(&wrapper, move || {
        *sink.borrow_mut() = Some(oauth_failure_message(&crate::i18n::use_i18n(), &failure));
        view! { <div></div> }.into_any()
    });
    out.borrow().clone().flatten()
}

const RAW_APPLE_1000: &str = "apple sign-in failed (code 1000): The operation couldn't be completed. (com.apple.AuthenticationServices.AuthorizationError error 1000.) (check that the installed build embeds the Sign in with Apple entitlement and the device is signed into iCloud)";

/// uwuwu#3181 OE-3181-1, OE-3181-3: the Apple code-1000 rejection (no
/// entitlement in the build, no iCloud sign-in) becomes the "sign in another
/// way" phrase; no plugin text reaches the message.
#[wasm_bindgen_test]
async fn apple_code_1000_maps_to_the_unavailable_phrase_without_plugin_text() {
    let failure = classify_plugin_error(&format!(
        "invoke('plugin:aswebauth|sign_in_with_apple') rejected: JsValue(\"{RAW_APPLE_1000}\")"
    ));
    let message = oauth_failure_message_probe(failure).expect("unavailable must produce a message");
    for technical in ["invoke", "JsValue", "entitlement", "code 1000", "com.apple"] {
        assert!(
            !message.contains(technical),
            "the alert must not carry `{technical}`: {message}"
        );
    }
    assert!(
        message.contains("Sign in another way"),
        "an unavailable provider must point to other methods, got: {message}"
    );
}

/// OE-3181-2: a dismissed provider window renders no alert at all.
#[wasm_bindgen_test]
async fn cancelled_oauth_failure_renders_no_message() {
    assert_eq!(
        oauth_failure_message_probe(classify_plugin_error("cancelled")),
        None
    );
}

/// OE-3181-4, OE-3181-5, OE-3181-6: every remaining reason maps to its own
/// parameterless locale phrase; the raw text stays in `tracing`.
#[wasm_bindgen_test]
async fn oauth_failures_map_to_their_reason_phrases() {
    let exchange = oauth_failure_message_probe(OAuthFailure::Exchange).unwrap();
    assert!(
        exchange.contains("Sign-in did not complete"),
        "a refused exchange: {exchange}"
    );
    let network = oauth_failure_message_probe(OAuthFailure::Network).unwrap();
    assert!(
        network.contains("Network problem"),
        "a transport failure: {network}"
    );
    let failed = oauth_failure_message_probe(OAuthFailure::Failed).unwrap();
    assert!(
        failed.contains("Could not sign in"),
        "an unknown failure: {failed}"
    );
    for message in [exchange, network, failed] {
        assert!(
            !message.contains("API error") && !message.contains(':'),
            "no raw error text in `{message}`"
        );
    }
    assert_eq!(
        oauth_failure_message_probe(OAuthFailure::Message("ready phrase".to_string())),
        Some("ready phrase".to_string()),
        "a rendered message passes through unchanged"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Profile: SettingsCard / PersonalDataCard
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn settings_card_renders_version_metadata() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <crate::pages::profile::settings_card::SettingsCard test_id="sc1" /> }.into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"sc1\"]")
        .unwrap()
        .unwrap();
    // Version row renders on its own line; commit and build date are
    // demoted to one muted mono sub-line (uwuwu#2648) — still rendered
    // for bug reports, just no longer equal-weight rows.
    let rows = card.query_selector_all(".font-mono").unwrap().length();
    assert_eq!(
        rows, 2,
        "version row + demoted build-info line must render; got {rows}"
    );
    let build_info = card
        .query_selector("[data-testid=\"profile-build-info\"]")
        .unwrap()
        .unwrap();
    let text = build_info.text_content().unwrap_or_default();
    // Structural check, not a `.contains("unknown")` value probe: on
    // dev/CI builds COMMIT and BUILD_DATE are both the "unknown"
    // fallback (build.rs), so each half of the sub-line must end with
    // its value and carry a non-empty label before it (uwuwu#2648
    // tester pin).
    let parts: Vec<&str> = text.split('·').map(str::trim).collect();
    assert_eq!(
        parts.len(),
        2,
        "commit and build date share one sub-line separated by a middle dot; got: {text}"
    );
    let commit_part = parts[0];
    let date_part = parts[1];
    let commit = crate::core::version::COMMIT;
    let date = crate::core::version::BUILD_DATE;
    assert!(
        commit_part.ends_with(commit),
        "commit half must end with the COMMIT value ({commit:?}); got: {commit_part:?}"
    );
    assert!(
        !commit_part[..commit_part.len() - commit.len()]
            .trim()
            .is_empty(),
        "commit half must carry a label before the value; got: {commit_part:?}"
    );
    assert!(
        date_part.ends_with(date),
        "build-date half must end with the BUILD_DATE value ({date:?}); got: {date_part:?}"
    );
    assert!(
        !date_part[..date_part.len() - date.len()].trim().is_empty(),
        "build-date half must carry a label before the value; got: {date_part:?}"
    );
}

#[wasm_bindgen_test]
async fn personal_data_card_idle_status_renders_controls() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <crate::pages::profile::personal_data_card::PersonalDataCard
                username=RwSignal::new("ivan.petrov".to_string())
                selected_language=RwSignal::new(origa::domain::NativeLanguage::Russian)
                selected_daily_load=RwSignal::new(origa::domain::DailyLoad::Medium)
                save_status=Signal::from(
                    crate::pages::profile::content::AutoSaveStatus::Idle
                )
                on_username_change=Callback::new(|_| ())
                on_language_change=Callback::new(|_| ())
                on_daily_load_change=Callback::new(|_| ())
                on_retry=Callback::new(|_| ())
                test_id="pd1"
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"pd1\"]")
        .unwrap()
        .unwrap();
    // The embedded language toggle renders inside the card
    assert!(
        card.query_selector("[data-testid=\"lang-toggle-en\"]")
            .unwrap()
            .is_some(),
        "the native-language toggle must be embedded"
    );
    // The display-name editor renders, prefilled with the current username
    let name_input = card
        .query_selector("[data-testid=\"profile-username-input\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert_eq!(
        name_input.value(),
        "ivan.petrov",
        "the name input must be prefilled with the stored username"
    );
}

// =========================================================================
// OAuth buttons — programmatic Umami events (uwuwu#2594 D-class)
// =========================================================================

/// The declarative `data-umami-event` attributes are gone (they raced
/// the OAuth navigation away from the page); the events now fire
/// programmatively through `queue_login_event`, the synchronous first
/// line of each click handler. This pin inverts the old DOM contract:
/// no declarative attributes in the rendered DOM, and the `attr:`
/// literal-prefix regression (uwuwu#1453) stays pinned shut.
#[wasm_bindgen_test]
async fn oauth_buttons_render_without_declarative_umami_attributes() {
    let wrapper = create_wrapper();
    mount_with_stores(&wrapper, |_auth, _connectivity| {
        view! {
            <crate::pages::login::oauth_buttons::OAuthButtons test_id="obt" />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper.inner_html();
    let doc = Html::parse_fragment(&html);
    // Positive anchor first: all three OAuth buttons must render, otherwise
    // the absence asserts below would pass vacuously on an empty fragment.
    for test_id in ["obt-apple", "obt-google", "obt-yandex"] {
        let selector =
            Selector::parse(&format!("button[data-testid=\"{test_id}\"]")).expect("valid selector");
        let button = doc.select(&selector).next().unwrap_or_else(|| {
            panic!("OAuth button {test_id} must render before the attribute check")
        });
        assert!(
            button.value().attr("data-umami-event").is_none(),
            "{test_id} must not carry a declarative data-umami-event attribute (uwuwu#2594 D-class)"
        );
    }
    let selector = Selector::parse("button[data-umami-event]").expect("valid selector");
    let rendered: Vec<&str> = doc
        .select(&selector)
        .filter_map(|el| el.value().attr("data-umami-event"))
        .collect();
    assert!(
        rendered.is_empty(),
        "OAuth buttons must not carry declarative data-umami-event attributes, got {rendered:?}"
    );
    for node in doc.tree.nodes() {
        if let Some(el) = node.value().as_element() {
            for (name, _) in el.attrs() {
                assert!(
                    !name.starts_with("attr:"),
                    "literal attr: prefix reached the DOM: {name}"
                );
            }
        }
    }
}

/// `queue_login_event` is the synchronous prefix every OAuth click
/// handler runs before `spawn_local` navigates away — pinned directly
/// because a live button click in this harness would set
/// `location.href` on the test page (the browser path of
/// `open_oauth_url`). With no tracker loaded, each call must land in
/// the pending queue exactly once, synchronously readable.
#[wasm_bindgen_test]
fn oauth_queue_login_event_queues_each_provider_event() {
    use crate::pages::login::oauth_buttons::queue_login_event;
    use crate::repository::OAuthProvider;
    use crate::test_support::{pending_umami_event_names, reset_umami_globals};

    let window = web_sys::window().expect("window in browser test");
    reset_umami_globals(&window);

    queue_login_event(OAuthProvider::Google);
    queue_login_event(OAuthProvider::Yandex);
    queue_login_event(OAuthProvider::Apple);

    assert_eq!(
        pending_umami_event_names(&window),
        ["login_google", "login_yandex", "login_apple"],
        "each OAuth click prefix must queue its login event exactly once, in order"
    );
    reset_umami_globals(&window);
}

/// `login_submit` fires on the submit button CLICK (not on form submit:
/// Enter-submit stays uncounted per ADR-054 §5). A live click in the
/// harness is safe here — the form handler prevents default and the
/// empty credentials fail validation without navigating anywhere.
#[wasm_bindgen_test]
async fn login_submit_click_queues_event_button_has_no_declarative_attr() {
    use crate::test_support::{pending_umami_event_names, reset_umami_globals};

    let window = web_sys::window().expect("window in browser test");
    reset_umami_globals(&window);

    let wrapper = create_wrapper();
    mount_with_stores(&wrapper, |_auth, _connectivity| {
        view! {
            <crate::pages::login::email_password_form::EmailPasswordForm
                on_submit=Callback::new(|_: (String, String)| {})
            />
        }
        .into_any()
    });
    tick().await;

    let button = wrapper
        .query_selector("[data-testid=\"login-submit\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(
        button.get_attribute("data-umami-event").is_none(),
        "submit button must not carry a declarative data-umami-event (uwuwu#2594 D-class)"
    );

    button.click();
    tick().await;

    assert_eq!(
        pending_umami_event_names(&window),
        ["login_submit"],
        "the submit click must queue login_submit exactly once"
    );
    reset_umami_globals(&window);
}
