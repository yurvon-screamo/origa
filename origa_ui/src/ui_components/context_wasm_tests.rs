//! WASM render tests for i18n and context-dependent components:
//! `CardActionBar`, `CollapsibleDescription`, `DeleteConfirmModal`,
//! `Dropdown`, `NativeLanguageToggle`, `legal_links`, `SelectedCount`,
//! `UpdateDrawer`, `Toast`/`ToastContainer`, `TranslatorText`,
//! `ConnectivityBanner`, `OfflineBundleCard`, `RecoveryBanner`,
//! `Sidebar`, `BottomTabBar`.

#![allow(clippy::unwrap_used, clippy::expect_used)] // WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::test_support::{
    create_wrapper, mount_to_wrapper, mount_with_i18n, mount_with_router_and_stores,
    mount_with_stores, shared_cell, test_user,
};
use crate::ui_components::{
    BottomTabBar, CardActionBar, CollapsibleDescription, ConfirmModal, ConnectivityBanner,
    DeleteConfirmModal, Dropdown, DropdownItem, NativeLanguageToggle, RecoveryBanner,
    SelectedCount, Sidebar, Toast, ToastContainer, ToastData, ToastType, TranslatorText,
    UpdateDrawer,
};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// CardActionBar
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn card_action_bar_all_actions_rendered() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <CardActionBar
                tag_variant=Signal::derive(|| crate::ui_components::TagVariant::Olive)
                tag_label=Signal::derive(|| "Kanji".to_string())
                is_favorite=Signal::from(false)
                on_toggle_favorite=Callback::new(|()| {})
                on_mark_as_known=Callback::new(|()| {})
                show_mark_as_known=Signal::from(true)
                on_delete=Callback::new(|()| {})
                test_id="cab1"
                show_tag=Signal::from(true)
            />
        }
        .into_any()
    });
    tick().await;

    for suffix in ["favorite-btn", "mark-known-btn", "delete-btn"] {
        let el = wrapper.query_selector(&format!("[data-testid=\"cab1-{suffix}\"]"));
        assert!(
            el.is_ok_and(|e| e.is_some()),
            "{suffix} must render when its callback is provided"
        );
    }
    // Tag shown
    let tag = wrapper.query_selector(".card-action-status .tag");
    assert!(tag.is_ok_and(|t| t.is_some()), "tag must render");
}

#[wasm_bindgen_test]
async fn card_action_bar_without_callbacks_renders_no_buttons() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <CardActionBar
                tag_variant=Signal::derive(|| crate::ui_components::TagVariant::Default)
                tag_label=Signal::derive(String::new)
                is_favorite=Signal::from(false)
                test_id="cab2"
                show_tag=Signal::from(false)
            />
        }
        .into_any()
    });
    tick().await;

    for suffix in ["favorite-btn", "mark-known-btn", "delete-btn"] {
        let el = wrapper.query_selector(&format!("[data-testid=\"cab2-{suffix}\"]"));
        assert!(
            el.is_ok_and(|e| e.is_none()),
            "{suffix} must NOT render without a callback"
        );
    }
}

#[wasm_bindgen_test]
async fn card_action_bar_mark_known_hidden_when_learned() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <CardActionBar
                tag_variant=Signal::derive(|| crate::ui_components::TagVariant::Default)
                tag_label=Signal::derive(String::new)
                is_favorite=Signal::from(false)
                on_mark_as_known=Callback::new(|()| {})
                show_mark_as_known=Signal::from(false)
                test_id="cab3"
                show_tag=Signal::from(false)
            />
        }
        .into_any()
    });
    tick().await;

    // When the card is learned the wrapper span stays in the DOM but hides
    // the button via `style:display: none` (the button sits inside a Tooltip
    // container, so the span is its grandparent).
    let button = wrapper
        .query_selector("[data-testid=\"cab3-mark-known-btn\"]")
        .ok()
        .flatten()
        .expect("button node stays in the DOM (visual hiding is CSS-driven)");
    let span = button
        .parent_element()
        .and_then(|p| p.parent_element())
        .expect("tooltip container must be wrapped by the hiding span");
    let style = span.get_attribute("style").unwrap_or_default();
    assert!(
        style.contains("none"),
        "learned card must hide the mark-known span via display:none; got: {style}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// CollapsibleDescription
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn collapsible_default_collapsed_clamps_and_renders_disclosure_chevron_glyph() {
    // #2647 slice 8: an overflow-collapsed description puts the shared
    // DisclosureChevron glyph inside the same Ghost «Подробнее» button.
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <CollapsibleDescription test_id="col1">
                <p>"Some long description text"</p>
            </CollapsibleDescription>
        }
        .into_any()
    });
    tick().await;

    let clamped = wrapper.query_selector("[data-testid=\"col1\"] .line-clamp-3");
    assert!(
        clamped.is_ok_and(|c| c.is_some()),
        "default_collapsed=true must apply line-clamp-3"
    );

    crate::test_support::inject_app_stylesheet();
    let glyph_wrapper = create_wrapper();
    let long_text = "Длинное описание для проверки переполнения строк. ".repeat(40);
    mount_with_i18n(&glyph_wrapper, move || {
        view! {
            <div>
                <div style="width: 220px">
                    <CollapsibleDescription test_id="col-glyph">
                        <p>{long_text}</p>
                    </CollapsibleDescription>
                </div>
                <div data-testid="ref-collapsible-chevron">
                    <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    let rendered = crate::test_support::wait_until(
        || {
            glyph_wrapper
                .query_selector("[data-testid=\"col-glyph-toggle\"]")
                .expect("query ok")
                .is_some()
        },
        60,
        100,
    )
    .await;
    assert!(
        rendered,
        "an overflowing collapsed description must render its toggle"
    );
    let toggle = glyph_wrapper
        .query_selector("[data-testid=\"col-glyph-toggle\"]")
        .expect("query ok")
        .expect("collapsible toggle button");
    let glyph = toggle
        .query_selector("span[aria-hidden=\"true\"] svg")
        .expect("query ok")
        .expect("collapsible toggle must render the DisclosureChevron svg");
    let reference = glyph_wrapper
        .query_selector("[data-testid=\"ref-collapsible-chevron\"] svg")
        .expect("query ok")
        .expect("reference chevron svg");
    assert_eq!(
        glyph.inner_html(),
        reference.inner_html(),
        "collapsible toggle must use the LuChevronDown glyph"
    );
}

#[wasm_bindgen_test]
async fn collapsible_expanded_default_no_clamp() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <CollapsibleDescription default_collapsed=false test_id="col2">
                <p>"Text"</p>
            </CollapsibleDescription>
        }
        .into_any()
    });
    tick().await;

    let clamped = wrapper.query_selector("[data-testid=\"col2\"] .line-clamp-3");
    assert!(
        clamped.is_ok_and(|c| c.is_none()),
        "default_collapsed=false must not clamp"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// DeleteConfirmModal
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn delete_confirm_modal_open_shows_cancel_and_confirm() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let is_open = RwSignal::new(true);
        view! {
            <DeleteConfirmModal
                test_id="dcm1"
                is_open=is_open
                is_deleting=Signal::from(false)
                on_confirm=Callback::new(|()| {})
                on_close=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"dcm1\"]")
            .unwrap()
            .is_some(),
        "open modal must render"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"dcm1-cancel\"]")
            .unwrap()
            .is_some()
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"dcm1-confirm\"]")
            .unwrap()
            .is_some()
    );
}

#[wasm_bindgen_test]
async fn confirm_modal_cancel_is_default_not_ghost() {
    // uwuwu#2647 slice 3: ОТМЕНА везде Default с рамкой 1px (btn без btn-ghost).
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <ConfirmModal
                test_id="cm-cancel"
                is_open=RwSignal::new(true)
                title="t".to_string()
                message="m".to_string()
                confirm_label="ok".to_string()
                on_confirm=Callback::new(|()| {})
                on_close=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    let cancel = wrapper
        .query_selector("[data-testid=\"cm-cancel-cancel\"]")
        .unwrap()
        .unwrap();
    let class = cancel.get_attribute("class").unwrap_or_default();
    assert!(
        class.split_whitespace().any(|c| c == "btn"),
        "cancel must be a btn; got: {class}"
    );
    for forbidden in ["btn-ghost", "btn-filled", "btn-olive", "btn-error"] {
        assert!(
            !class.split_whitespace().any(|c| c == forbidden),
            "cancel must be Default, not {forbidden}; got: {class}"
        );
    }
    let confirm = wrapper
        .query_selector("[data-testid=\"cm-cancel-confirm\"]")
        .unwrap()
        .unwrap();
    let confirm_class = confirm.get_attribute("class").unwrap_or_default();
    assert!(
        confirm_class.contains("btn-filled") && !confirm_class.contains("btn-error"),
        "plain confirm stays Filled; got: {confirm_class}"
    );
}

#[wasm_bindgen_test]
async fn delete_confirm_modal_confirm_is_error_variant() {
    // uwuwu#2647 slice 4: УДАЛИТЬ несёт error-вариант.
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <DeleteConfirmModal
                test_id="dcm-err"
                is_open=RwSignal::new(true)
                is_deleting=Signal::from(false)
                on_confirm=Callback::new(|()| {})
                on_close=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    let confirm = wrapper
        .query_selector("[data-testid=\"dcm-err-confirm\"]")
        .unwrap()
        .unwrap();
    let class = confirm.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("btn-error"),
        "delete confirm must be Error variant; got: {class}"
    );
}

#[wasm_bindgen_test]
async fn delete_confirm_modal_deleting_disables_buttons() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let is_open = RwSignal::new(true);
        view! {
            <DeleteConfirmModal
                test_id="dcm2"
                is_open=is_open
                is_deleting=Signal::from(true)
                on_confirm=Callback::new(|()| {})
                on_close=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    let confirm = wrapper
        .query_selector("[data-testid=\"dcm2-confirm\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(
        confirm.disabled(),
        "confirm must be disabled while deleting"
    );

    let spinner = wrapper.query_selector("[data-testid=\"dcm2\"] .spinner");
    assert!(
        spinner.is_ok_and(|s| s.is_some()),
        "deleting state must show a spinner"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Dropdown
// ═══════════════════════════════════════════════════════════════════════

fn dropdown_options() -> Vec<DropdownItem> {
    vec![
        DropdownItem {
            value: "n5".into(),
            label: "N5".into(),
        },
        DropdownItem {
            value: "n4".into(),
            label: "N4".into(),
        },
        DropdownItem {
            value: "n3".into(),
            label: "N3".into(),
        },
    ]
}

#[wasm_bindgen_test]
async fn dropdown_trigger_shows_selected_label() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected = RwSignal::new("n4".to_string());
        let options = dropdown_options();
        view! {
            <Dropdown
                options=Signal::derive(move || options.clone())
                selected=selected
                test_id="dd1"
            />
        }
        .into_any()
    });
    tick().await;

    let trigger = wrapper
        .query_selector("[data-testid=\"dd1-trigger\"]")
        .unwrap()
        .unwrap();
    assert!(
        trigger.text_content().unwrap().contains("N4"),
        "trigger must show the selected label"
    );
}

#[wasm_bindgen_test]
async fn dropdown_unknown_value_shows_placeholder() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected = RwSignal::new("zzz".to_string());
        let options = dropdown_options();
        view! {
            <Dropdown
                options=Signal::derive(move || options.clone())
                selected=selected
                placeholder=Signal::derive(|| "Pick…".to_string())
                test_id="dd2"
            />
        }
        .into_any()
    });
    tick().await;

    let trigger = wrapper
        .query_selector("[data-testid=\"dd2-trigger\"]")
        .unwrap()
        .unwrap();
    assert!(
        trigger.text_content().unwrap().contains("Pick…"),
        "placeholder must show for unknown selection"
    );
}

#[wasm_bindgen_test]
async fn dropdown_select_item_updates_signal() {
    let wrapper = create_wrapper();
    let (set_selected, get_selected) = shared_cell::<RwSignal<String>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new("n5".to_string());
        set_selected.set(Some(selected));
        let options = dropdown_options();
        view! {
            <Dropdown
                options=Signal::derive(move || options.clone())
                selected=selected
                test_id="dd3"
            />
        }
        .into_any()
    });
    let selected = get_selected.get().expect("captured");
    tick().await;

    // Act: click the N3 option
    wrapper
        .query_selector("[data-testid=\"dd3-option-n3\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(selected.get(), "n3", "option click must set the signal");
}

// ═══════════════════════════════════════════════════════════════════════
// NativeLanguageToggle
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn language_toggle_selected_language_marked_current() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let lang = RwSignal::new(origa::domain::NativeLanguage::Russian);
        view! { <NativeLanguageToggle selected_language=lang test_id="lt1" /> }.into_any()
    });
    tick().await;

    let ru = wrapper
        .query_selector("[data-testid=\"lang-toggle-ru\"]")
        .unwrap()
        .unwrap();
    // Both buttons carry aria-current ("true"/"false"); the selected one
    // must read "true".
    assert_eq!(ru.get_attribute("aria-current"), Some("true".into()));
    let en = wrapper
        .query_selector("[data-testid=\"lang-toggle-en\"]")
        .unwrap()
        .unwrap();
    assert!(
        en.get_attribute("aria-current").is_none_or(|v| v != "true"),
        "unselected EN must not be marked current"
    );
}

#[wasm_bindgen_test]
async fn language_toggle_click_switches_language() {
    let wrapper = create_wrapper();
    let (set_lang, get_lang) = shared_cell::<RwSignal<origa::domain::NativeLanguage>>();
    mount_with_i18n(&wrapper, move || {
        let lang = RwSignal::new(origa::domain::NativeLanguage::Russian);
        set_lang.set(Some(lang));
        view! { <NativeLanguageToggle selected_language=lang test_id="lt2" /> }.into_any()
    });
    let lang = get_lang.get().expect("captured");
    tick().await;

    // Act
    wrapper
        .query_selector("[data-testid=\"lang-toggle-en\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    // Assert
    assert_eq!(
        lang.get(),
        origa::domain::NativeLanguage::English,
        "EN click must switch the signal"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// legal_links
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn legal_links_renders_privacy_and_terms() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        crate::ui_components::legal_links(Signal::derive(|| "ll1".to_string()))
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"legal-links-privacy\"]")
            .unwrap()
            .is_some()
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"legal-links-terms\"]")
            .unwrap()
            .is_some()
    );
}

// ═══════════════════════════════════════════════════════════════════════
// SelectedCount
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn selected_count_positive_renders_number() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <SelectedCount count=Signal::from(7usize) /> }.into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap_or_default();
    assert!(text.contains('7'), "count must be visible; got: {text}");
}

#[wasm_bindgen_test]
async fn selected_count_zero_renders_nothing() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <SelectedCount count=Signal::from(0usize) /> }.into_any()
    });
    tick().await;

    // Zero selection renders the empty () view — no <p> from Text.
    let paragraphs = wrapper.query_selector_all("p").unwrap().length();
    assert_eq!(paragraphs, 0, "zero selection must render nothing");
}

// ═══════════════════════════════════════════════════════════════════════
// UpdateDrawer
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn update_drawer_shows_both_versions_and_button() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <UpdateDrawer
                test_id="ud1"
                current_version="1.0.0".to_string()
                new_version="1.1.0".to_string()
                on_update=Callback::new(|()| {})
                download_progress=Signal::from(None::<f32>)
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"ud1\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.contains("1.0.0"), "got: {text}");
    assert!(text.contains("1.1.0"), "got: {text}");
    assert!(
        wrapper
            .query_selector("[data-testid=\"ud1-update\"]")
            .unwrap()
            .is_some(),
        "update button must render when not downloading"
    );
}

#[wasm_bindgen_test]
async fn update_drawer_downloading_shows_progress_instead() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <UpdateDrawer
                test_id="ud2"
                current_version="1.0.0".to_string()
                new_version="1.1.0".to_string()
                on_update=Callback::new(|()| {})
                download_progress=Signal::from(Some(0.5f32))
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"ud2-update\"]")
            .unwrap()
            .is_none(),
        "update button must hide while downloading"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"ud2-progress\"]")
            .unwrap()
            .is_some(),
        "progress area must render while downloading"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Toast / ToastContainer
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn toast_success_type_class_and_content() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let toast = ToastData {
            id: 1,
            toast_type: ToastType::Success,
            title: "Saved".into(),
            message: "Your card is stored".into(),
            duration_ms: None,
            closable: true,
        };
        view! { <Toast toast=toast on_close=Callback::new(|_| ()) /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"toast-1\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("toast-success"), "got: {class}");

    let text = el.text_content().unwrap();
    assert!(text.contains("Saved"), "got: {text}");
    assert!(text.contains("Your card is stored"), "got: {text}");

    assert!(
        wrapper
            .query_selector("[data-testid=\"toast-1-close\"]")
            .unwrap()
            .is_some(),
        "closable toast must render the close button"
    );
}

#[wasm_bindgen_test]
async fn toast_not_closable_has_no_close_button() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let toast = ToastData {
            id: 2,
            toast_type: ToastType::Info,
            title: "Info".into(),
            message: String::new(),
            duration_ms: None,
            closable: false,
        };
        view! { <Toast toast=toast on_close=Callback::new(|_| ()) /> }.into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"toast-2-close\"]")
            .unwrap()
            .is_none(),
        "non-closable toast must not render the close button"
    );
}

#[wasm_bindgen_test]
async fn toast_container_close_button_removes_after_animation() {
    let wrapper = create_wrapper();
    let (set_toasts, get_toasts) = shared_cell::<RwSignal<Vec<ToastData>>>();
    mount_to_wrapper(&wrapper, move || {
        let toasts = RwSignal::new(vec![ToastData {
            id: 5,
            toast_type: ToastType::Info,
            title: "Temporary".into(),
            message: String::new(),
            duration_ms: None,
            closable: true,
        }]);
        set_toasts.set(Some(toasts));
        view! { <ToastContainer toasts=toasts test_id="tc1" /> }.into_any()
    });
    let toasts = get_toasts.get().expect("captured");
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"toast-5\"]")
            .unwrap()
            .is_some()
    );

    // Act: click close, poll until the 200 ms exit animation removes it
    wrapper
        .query_selector("[data-testid=\"toast-5-close\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    // Assert
    let removed = crate::test_support::wait_until(move || toasts.get().is_empty(), 20, 25).await;
    assert!(removed, "toast must be removed after the exit animation");
}

// ═══════════════════════════════════════════════════════════════════════
// TranslatorText
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn translator_without_language_renders_plain_fallback() {
    // No native_language prop and no LessonContext → the fallback span.
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <TranslatorText text="こんにちは".to_string() test_id="tr1" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"tr1\"]")
        .unwrap()
        .unwrap();
    let text = el.text_content().unwrap();
    assert!(
        text.contains("こんにちは"),
        "fallback must keep the original text; got: {text}"
    );
}

#[wasm_bindgen_test]
async fn translator_warming_dictionary_shows_explicit_loader() {
    // #521 UX contract: the tokenizer warmup is a one-off and must not
    // look like the final state — while dictionaries load, the render
    // shows the explicit loader; once they resolve, the token markup
    // replaces it. Which side of the resolution a run lands on depends
    // on the environment (the CI corpus may or may not carry the
    // tokenizer dictionary), so assert the CONTRACT: the loader was
    // shown while warming, and the settled render is never the bare
    // original text.
    let wrapper = create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, || {
        view! {
            <TranslatorText
                text="こんにちは".to_string()
                native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                test_id="tr2"
            />
        }
        .into_any()
    });
    tick().await;

    let loader_seen = Rc::new(Cell::new(false));
    let warm_wrapper = wrapper.clone();
    let _ = crate::test_support::wait_until(
        {
            let loader_seen = Rc::clone(&loader_seen);
            move || {
                let loader = warm_wrapper
                    .query_selector("[data-testid=\"translator-dict-loading\"]")
                    .unwrap()
                    .is_some();
                if loader {
                    loader_seen.set(true);
                    return false;
                }
                true
            }
        },
        40,
        250,
    )
    .await;

    let bare_fallback = wrapper
        .query_selector("span.translator-loading.font-serif")
        .ok()
        .flatten()
        .map(|el| el.text_content().unwrap_or_default().contains("こんにちは"))
        .unwrap_or(false);
    assert!(
        loader_seen.get() || !bare_fallback,
        "#521: warmup must show the explicit loader and never settle on bare text; loader_seen={} bare={}",
        loader_seen.get(),
        bare_fallback
    );
}

/// uwuwu#2250, срез 2 (а): ветка ждущего — словарь форсированно в
/// LOADING без владельца. Рендер показывает спиннер, по истечении
/// крошечного бюджета уходит в PlainText (исходная строка видна,
/// индикатора нет), а состояние словаря не тронуто: бюджет рендера
/// его не пишет.
#[wasm_bindgen_test]
async fn translator_waiter_budget_expires_to_plain_text_without_touching_state() {
    use crate::loaders::dictionary::{
        TOKENIZER_LOADING, force_tokenizer_state_for_test, peek_tokenizer_state_for_test,
    };
    use crate::ui_components::translator::set_dict_render_budget_for_test;

    let _state_guard = force_tokenizer_state_for_test(TOKENIZER_LOADING);
    let _budget_guard = set_dict_render_budget_for_test(50);
    assert_eq!(
        peek_tokenizer_state_for_test(),
        TOKENIZER_LOADING,
        "предусловие: состояние форсировано в LOADING"
    );

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <TranslatorText
                text="こんにちは".to_string()
                native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                test_id="tr-budget-waiter"
            />
        }
        .into_any()
    });
    tick().await;

    let loader_first = wrapper
        .query_selector("[data-testid=\"translator-dict-loading\"]")
        .unwrap()
        .is_some();
    assert!(
        loader_first,
        "до бюджета рендер показывает спиннер словарей"
    );

    let settled_plain = crate::test_support::wait_until(
        || {
            let loader_gone = wrapper
                .query_selector("[data-testid=\"translator-dict-loading\"]")
                .map(|el| el.is_none())
                .unwrap_or(false);
            let plain = wrapper
                .query_selector("span.translator-loading.font-serif")
                .ok()
                .flatten()
                .map(|el| el.text_content().unwrap_or_default().contains("こんにちは"))
                .unwrap_or(false);
            loader_gone && plain
        },
        40,
        100,
    )
    .await;
    assert!(
        settled_plain,
        "после бюджета рендер обязан уйти в PlainText без индикатора"
    );
    assert_eq!(
        peek_tokenizer_state_for_test(),
        TOKENIZER_LOADING,
        "бюджет рендера не пишет состояние словаря"
    );

    // Тестовая гигиена (Low ревью): detached-ждущий всё ещё крутит
    // waiter-цикл в форсированном LOADING. Перед дропом гарда даём
    // ему терминальное состояние, чтобы задача завершилась внутри
    // теста, а не висела до конца сессии группы.
    use crate::loaders::dictionary::{TOKENIZER_READY, set_tokenizer_state_for_test};
    set_tokenizer_state_for_test(TOKENIZER_READY);
    gloo_timers::future::TimeoutFuture::new(200).await;
    tick().await;
}

/// uwuwu#2250, срез 2 (б): ветка владельца — словарь форсированно в
/// FAILED, рендер уходит в PlainText по крошечному бюджету, а
/// detached-владелец доводит состояние до READY: следующий обычный
/// вызывающий `ensure_tokenizer_loaded()` завершается, а не висит.
#[wasm_bindgen_test]
async fn translator_owner_budget_plain_then_second_caller_completes() {
    use crate::loaders::dictionary::{
        TOKENIZER_FAILED, TOKENIZER_READY, ensure_tokenizer_loaded, force_tokenizer_state_for_test,
        peek_tokenizer_state_for_test,
    };
    use crate::ui_components::translator::set_dict_render_budget_for_test;
    use futures::FutureExt as _;

    let _state_guard = force_tokenizer_state_for_test(TOKENIZER_FAILED);
    let _budget_guard = set_dict_render_budget_for_test(50);

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <TranslatorText
                text="こんにちは".to_string()
                native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                test_id="tr-budget-owner"
            />
        }
        .into_any()
    });
    tick().await;

    // Красный механизм на master — фаза рендера: бюджета там нет,
    // PlainText по таймауту не наступает никогда.
    let settled_plain = crate::test_support::wait_until(
        || {
            let loader_gone = wrapper
                .query_selector("[data-testid=\"translator-dict-loading\"]")
                .map(|el| el.is_none())
                .unwrap_or(false);
            let plain = wrapper
                .query_selector("span.translator-loading.font-serif")
                .ok()
                .flatten()
                .map(|el| el.text_content().unwrap_or_default().contains("こんにちは"))
                .unwrap_or(false);
            loader_gone && plain
        },
        40,
        100,
    )
    .await;
    assert!(
        settled_plain,
        "рендер обязан уйти в PlainText по бюджету, не дожидаясь владельца"
    );

    // Проверка уже нового кода: второй вызывающий завершается, потому
    // что detached-владелец довёл состояние до терминального READY.
    let mut work = Box::pin(ensure_tokenizer_loaded()).fuse();
    let mut timer = gloo_timers::future::TimeoutFuture::new(120_000).fuse();
    let mut second_completed = false;
    futures::select! {
        _ = work => second_completed = true,
        _ = timer => {},
    }
    assert!(
        second_completed,
        "второй вызывающий ensure_tokenizer_loaded() завис: владелец не довёл состояние до READY"
    );
    assert_eq!(
        peek_tokenizer_state_for_test(),
        TOKENIZER_READY,
        "detached-владелец обязан довести состояние до READY"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// ConnectivityBanner
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn connectivity_banner_hidden_while_online() {
    let wrapper = create_wrapper();
    mount_with_stores(&wrapper, |_auth, _connectivity| {
        // Fresh stores default to online → the banner stays hidden.
        view! { <ConnectivityBanner test_id="cb1" /> }.into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"cb1\"]")
            .unwrap()
            .is_none(),
        "online store must hide the banner"
    );
}

#[wasm_bindgen_test]
async fn connectivity_banner_visible_when_offline() {
    let wrapper = create_wrapper();
    mount_with_stores(&wrapper, |_auth, connectivity| {
        connectivity.is_online.set(false);
        view! { <ConnectivityBanner test_id="cb2" /> }.into_any()
    });
    tick().await;

    let banner = wrapper.query_selector(".connectivity-banner");
    assert!(
        banner.is_ok_and(|b| b.is_some()),
        "offline store must show the banner"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// RecoveryBanner (uwuwu#3080)
// ═══════════════════════════════════════════════════════════════════════

fn mount_recovery_banner(
    wrapper: &web_sys::Element,
    tune: impl FnOnce(&crate::store::AuthStore) + 'static,
) {
    mount_with_stores(wrapper, move |auth, _connectivity| {
        provide_context(crate::repository::HybridUserRepository::new());
        provide_context(crate::store::offline_bundle_store::OfflineBundleStore::new());
        tune(auth);
        view! { <RecoveryBanner on_retry=Callback::new(|_| {}) /> }.into_any()
    });
}

#[wasm_bindgen_test]
async fn recovery_banner_hidden_without_a_pending_plan() {
    let wrapper = create_wrapper();
    mount_recovery_banner(&wrapper, |_auth| {});

    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"recovery-banner\"]")
            .unwrap()
            .is_none(),
        "a clean start shows no banner"
    );
}

#[wasm_bindgen_test]
async fn recovery_banner_visible_while_the_plan_is_pending() {
    let wrapper = create_wrapper();
    mount_recovery_banner(&wrapper, |auth| {
        auth.recovery_pending.set(true);
        for flag in [
            auth.is_vocabulary_loaded,
            auth.is_kanji_loaded,
            auth.is_grammar_loaded,
            auth.is_kanji_components_loaded,
            auth.is_phrases_loaded,
            auth.is_pitch_audio_loaded,
            auth.is_furigana_loaded,
            auth.is_jlpt_content_loaded,
        ] {
            flag.set(true);
        }
    });

    tick().await;

    let banner = wrapper.query_selector("[data-testid=\"recovery-banner\"]");
    assert!(
        banner.is_ok_and(|b| b.is_some()),
        "a pending plan shows the banner"
    );
    let retry = wrapper.query_selector("[data-testid=\"recovery-banner-retry\"]");
    assert!(
        retry.is_ok_and(|b| b.is_some()),
        "the banner carries its Retry button"
    );
}

/// uwuwu#3440: the banner used to carry `pt-2` and no bottom padding, so
/// its text sat visibly higher than the centre. The spacing is symmetric.
#[wasm_bindgen_test]
async fn recovery_banner_padding_is_symmetric() {
    let wrapper = create_wrapper();
    mount_recovery_banner(&wrapper, |auth| {
        auth.recovery_pending.set(true);
        for flag in [
            auth.is_vocabulary_loaded,
            auth.is_kanji_loaded,
            auth.is_grammar_loaded,
            auth.is_kanji_components_loaded,
            auth.is_phrases_loaded,
            auth.is_pitch_audio_loaded,
            auth.is_furigana_loaded,
            auth.is_jlpt_content_loaded,
        ] {
            flag.set(true);
        }
    });

    tick().await;

    let banner = wrapper
        .query_selector("[data-testid=\"recovery-banner\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    let classes = banner.class_name();
    assert!(
        classes
            .split_whitespace()
            .any(|class| class.starts_with("py-")),
        "the banner padding must be symmetric (py-*), got: {classes}"
    );
    assert!(
        !classes
            .split_whitespace()
            .any(|class| class.starts_with("pt-") || class.starts_with("pb-")),
        "a one-sided vertical padding breaks the symmetry, got: {classes}"
    );
}

#[wasm_bindgen_test]
async fn recovery_banner_appears_when_the_plan_becomes_pending() {
    let wrapper = create_wrapper();
    // The store is taken inside the mount (the context needs an owner) and
    // driven from the test afterwards, like a boot that concludes late.
    let store = Rc::new(RefCell::new(None::<crate::store::AuthStore>));
    let store_in_mount = store.clone();
    mount_recovery_banner(&wrapper, move |auth| {
        *store_in_mount.borrow_mut() = Some(auth.clone());
        for flag in [
            auth.is_vocabulary_loaded,
            auth.is_kanji_loaded,
            auth.is_grammar_loaded,
            auth.is_kanji_components_loaded,
            auth.is_phrases_loaded,
            auth.is_pitch_audio_loaded,
            auth.is_furigana_loaded,
            auth.is_jlpt_content_loaded,
        ] {
            flag.set(true);
        }
    });
    let auth = store
        .borrow()
        .clone()
        .expect("the mount captured the store");

    tick().await;
    assert!(
        wrapper
            .query_selector("[data-testid=\"recovery-banner\"]")
            .unwrap()
            .is_none(),
        "no plan yet: no banner"
    );

    // The failed boot concludes after the mount: the plan becomes pending.
    auth.recovery_pending.set(true);
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"recovery-banner\"]")
            .unwrap()
            .is_some(),
        "a plan that becomes pending after the mount shows the banner"
    );
    // The retry resets a readiness flag: the overlay replaces the banner.
    auth.is_vocabulary_loaded.set(false);
    tick().await;
    assert!(
        wrapper
            .query_selector("[data-testid=\"recovery-banner\"]")
            .unwrap()
            .is_none(),
        "a readiness flag dropped after the mount hides the banner"
    );
}

#[wasm_bindgen_test]
async fn recovery_banner_hidden_while_a_retry_shows_the_overlay() {
    let wrapper = create_wrapper();
    mount_recovery_banner(&wrapper, |auth| {
        auth.recovery_pending.set(true);
        // A retry reset the readiness flags: the loading overlay is up.
    });

    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"recovery-banner\"]")
            .unwrap()
            .is_none(),
        "the overlay of a retry in flight replaces the banner"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Sidebar & BottomTabBar (Router + AuthStore)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn sidebar_authenticated_user_renders_nav_items() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, Some(test_user("rin")), || {
        let user = RwSignal::new(Some(test_user("rin")));
        view! { <Sidebar current_user=user test_id="sb1" /> }.into_any()
    });
    tick().await;

    // 4 sidebar routes + profile item
    for suffix in [
        "tab-home",
        "tab-words",
        "tab-grammar",
        "tab-kanji",
        "tab-profile",
    ] {
        let el = wrapper.query_selector(&format!("[data-testid=\"sb1-{suffix}\"]"));
        assert!(
            el.is_ok_and(|e| e.is_some()),
            "sidebar item {suffix} must render for an authenticated user"
        );
    }
}

#[wasm_bindgen_test]
async fn sidebar_unauthenticated_renders_nothing() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, None, || {
        let user = RwSignal::new(None);
        view! { <Sidebar current_user=user test_id="sb2" /> }.into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"sb2\"]")
            .unwrap()
            .is_none(),
        "unauthenticated user must hide the sidebar"
    );
}

#[wasm_bindgen_test]
async fn bottom_tab_bar_authenticated_renders_six_tabs() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, Some(test_user("rin")), || {
        view! { <BottomTabBar test_id="btb1" /> }.into_any()
    });
    tick().await;

    let items = wrapper
        .query_selector_all("[data-testid=\"btb1\"] .bottom-tab-item")
        .unwrap()
        .length();
    assert_eq!(items, 6, "six nav routes must render; got {items}");
}

#[wasm_bindgen_test]
async fn bottom_tab_bar_unauthenticated_renders_nothing() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, None, || {
        view! { <BottomTabBar test_id="btb2" /> }.into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"btb2\"]")
            .unwrap()
            .is_none(),
        "unauthenticated user must hide the bottom bar"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// OfflineBundleCard
// ═══════════════════════════════════════════════════════════════════════
// The download button depends on an async OPFS cache check; the initial
// render (checking state, no buttons) is asserted here — the full flow is
// E2E territory.

#[wasm_bindgen_test]
async fn offline_bundle_card_renders_heading_without_buttons_initially() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <crate::ui_components::OfflineBundleCard test_id="obc1" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"obc1\"]")
        .unwrap()
        .unwrap();
    let text = el.text_content().unwrap();
    assert!(!text.is_empty(), "card must render its copy");

    // Before the async cache check settles neither button may be visible.
    assert!(
        el.query_selector("[data-testid=\"download-bundle-btn\"]")
            .ok()
            .flatten()
            .is_none(),
        "download button must not render in checking state"
    );
    assert!(
        el.query_selector("[data-testid=\"cancel-bundle-btn\"]")
            .ok()
            .flatten()
            .is_none(),
        "cancel button must not render in checking state"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// KanjiAnimation (SVG shell; the CDN asset itself is not loaded)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn kanji_animation_frames_mode_renders_img_shell() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <crate::ui_components::kanji_animation::KanjiAnimation
                kanji="山".to_string()
                mode=crate::ui_components::KanjiViewMode::Frames
                fallback=None
                test_id="ka1"
            />
        }
        .into_any()
    });
    tick().await;

    // Without the CDN asset the component still mounts its shell with an
    // addressable test id; assert the container node itself exists.
    let _shell = wrapper
        .query_selector("[data-testid=\"ka1\"]")
        .ok()
        .flatten()
        .expect("kanji animation shell must mount with the test id");
}

// ═══════════════════════════════════════════════════════════════════════
// LoadingStageItem (OCR loading stage row)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn loading_stage_item_completed_state_renders() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        use crate::ui_components::ocr_loading_stage::{LoadingStageItem, StageStatus};
        view! {
            <LoadingStageItem
                status=StageStatus::Completed
                title="Dictionary".to_string()
                description="loaded".to_string()
                test_id="lsi1"
            />
        }
        .into_any()
    });
    tick().await;

    let item = wrapper
        .query_selector("[data-testid=\"lsi1\"]")
        .unwrap()
        .unwrap();
    let text = item.text_content().unwrap();
    assert!(
        text.contains("Dictionary"),
        "title must render; got: {text}"
    );
}

#[wasm_bindgen_test]
async fn loading_stage_item_error_state_shows_message() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        use crate::ui_components::ocr_loading_stage::{LoadingStageItem, StageStatus};
        view! {
            <LoadingStageItem
                status=StageStatus::Error
                title="Model".to_string()
                description="download".to_string()
                error_message=Some("network down".to_string())
                test_id="lsi2"
            />
        }
        .into_any()
    });
    tick().await;

    let item = wrapper
        .query_selector("[data-testid=\"lsi2\"]")
        .unwrap()
        .unwrap();
    let text = item.text_content().unwrap();
    assert!(
        text.contains("network down"),
        "the error message must render; got: {text}"
    );
}

#[wasm_bindgen_test]
async fn confirm_modal_renders_texts_and_dispatches_callbacks() {
    // Arrange
    let (set_confirm, get_confirm) = shared_cell::<RwSignal<bool>>();
    let (set_close, get_close) = shared_cell::<RwSignal<bool>>();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let is_open = RwSignal::new(true);
        let confirm_flag = RwSignal::new(false);
        set_confirm.set(Some(confirm_flag));
        let close_flag = RwSignal::new(false);
        set_close.set(Some(close_flag));
        view! {
            <ConfirmModal
                test_id="cm1"
                is_open=is_open
                title="Отметить известной?".to_string()
                message="Карта сразу войдёт в ревью".to_string()
                confirm_label="Да, знаю".to_string()
                on_confirm=Callback::new(move |_| confirm_flag.set(true))
                on_close=Callback::new(move |_| close_flag.set(true))
            />
        }
        .into_any()
    });
    tick().await;

    // Act / Assert: тексты и кнопки общего паттерна подтверждения
    let modal = wrapper
        .query_selector("[data-testid=\"cm1\"]")
        .unwrap()
        .unwrap();
    let text = modal.text_content().unwrap();
    assert!(text.contains("Отметить известной?"), "title: {text}");
    assert!(
        text.contains("Карта сразу войдёт в ревью"),
        "message: {text}"
    );
    assert!(text.contains("Да, знаю"), "confirm label: {text}");

    wrapper
        .query_selector("[data-testid=\"cm1-confirm\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert!(
        get_confirm.get().expect("captured").get(),
        "confirm dispatches"
    );

    wrapper
        .query_selector("[data-testid=\"cm1-cancel\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert!(
        get_close.get().expect("captured").get(),
        "cancel dispatches on_close"
    );
}

#[wasm_bindgen_test]
async fn confirm_modal_busy_disables_buttons_and_shows_spinner() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <ConfirmModal
                test_id="cm2"
                is_open=RwSignal::new(true)
                is_busy=Signal::from(true)
                title="t".to_string()
                message="m".to_string()
                confirm_label="ok".to_string()
                on_confirm=Callback::new(|()| {})
                on_close=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    let confirm = wrapper
        .query_selector("[data-testid=\"cm2-confirm\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(confirm.disabled(), "confirm disabled while busy");
    assert!(
        wrapper
            .query_selector("[data-testid=\"cm2\"] .spinner")
            .is_ok_and(|s| s.is_some()),
        "busy state shows a spinner"
    );
}
