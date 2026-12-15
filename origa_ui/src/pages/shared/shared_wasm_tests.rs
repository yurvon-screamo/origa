//! WASM render tests for `pages/shared` components: `LoadMoreButton`,
//! `MarkAsKnownButton`, `DailyLoadSelector`, `DailyLoadList`, `GroupedGrid`.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::pages::shared::{
    DailyLoadList, DailyLoadSelector, GroupedGrid, LoadMoreButton, MarkAsKnownButton,
};
use crate::test_support::{create_wrapper, mount_with_i18n, shared_cell};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// LoadMoreButton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn load_more_button_hidden_when_all_visible() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let visible_count = RwSignal::new(50usize);
        view! {
            <LoadMoreButton visible_count=visible_count total=Signal::from(50usize) test_id="lm1" />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"lm1\"]")
            .unwrap()
            .is_none(),
        "button must hide when everything is visible"
    );
}

#[wasm_bindgen_test]
async fn load_more_button_click_increases_by_page_size() {
    let wrapper = create_wrapper();
    let (set_count, get_count) = shared_cell::<RwSignal<usize>>();
    mount_with_i18n(&wrapper, move || {
        let visible_count = RwSignal::new(50usize);
        set_count.set(Some(visible_count));
        view! {
            <LoadMoreButton visible_count=visible_count total=Signal::from(130usize) test_id="lm2" />
        }
        .into_any()
    });
    let visible_count = get_count.get().expect("captured");
    tick().await;

    // Act
    wrapper
        .query_selector("[data-testid=\"lm2\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    // Assert: 50 + 50 = 100, capped below the total 130
    assert_eq!(visible_count.get(), 100);
}

#[wasm_bindgen_test]
async fn load_more_button_click_caps_at_total() {
    let wrapper = create_wrapper();
    let (set_count, get_count) = shared_cell::<RwSignal<usize>>();
    mount_with_i18n(&wrapper, move || {
        let visible_count = RwSignal::new(100usize);
        set_count.set(Some(visible_count));
        view! {
            <LoadMoreButton visible_count=visible_count total=Signal::from(120usize) test_id="lm3" />
        }
        .into_any()
    });
    let visible_count = get_count.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"lm3\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(visible_count.get(), 120, "must cap at the total");
}

#[wasm_bindgen_test]
async fn load_more_button_label_shows_remaining_count() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let visible_count = RwSignal::new(10usize);
        view! {
            <LoadMoreButton visible_count=visible_count total=Signal::from(35usize) test_id="lm4" />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"lm4\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        text.contains("25"),
        "remaining count must be shown; got: {text}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// MarkAsKnownButton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn mark_as_known_button_idle_renders_check_icon() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <MarkAsKnownButton on_click=Callback::new(|()| {}) test_id="mk1" /> }.into_any()
    });
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"mk1\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(!btn.disabled(), "idle button must be enabled");

    let svg = btn.query_selector("svg");
    assert!(svg.is_ok_and(|s| s.is_some()), "check icon must render");
}

#[wasm_bindgen_test]
async fn mark_as_known_button_pending_shows_spinner_and_disables() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <MarkAsKnownButton
                on_click=Callback::new(|()| {})
                pending=Signal::from(true)
                test_id="mk2"
            />
        }
        .into_any()
    });
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"mk2\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(btn.disabled(), "pending button must be disabled");

    let spinner = btn.query_selector(".spinner");
    assert!(
        spinner.is_ok_and(|s| s.is_some()),
        "pending state must show a spinner"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// DailyLoadSelector
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn daily_load_selector_renders_six_options() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected = RwSignal::new(origa::domain::DailyLoad::Medium);
        view! { <DailyLoadSelector selected_load=selected /> }.into_any()
    });
    tick().await;

    let count = wrapper.query_selector_all("button.btn").unwrap().length();
    assert_eq!(count, 6, "six daily-load options must render; got {count}");

    // Uniform tempo grid (uwuwu#2564): the six options sit in a
    // two-column grid, not a ragged flex-wrap run.
    let in_grid = wrapper
        .query_selector_all(".grid-cols-2 button")
        .unwrap()
        .length();
    assert_eq!(
        in_grid, 6,
        "all six daily-load options must be grid cells; got {in_grid}"
    );
}

#[wasm_bindgen_test]
async fn daily_load_selector_click_switches_selection() {
    let wrapper = create_wrapper();
    let (set_load, get_load) = shared_cell::<RwSignal<origa::domain::DailyLoad>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new(origa::domain::DailyLoad::Minimal);
        set_load.set(Some(selected));
        view! { <DailyLoadSelector selected_load=selected /> }.into_any()
    });
    let selected = get_load.get().expect("captured");
    tick().await;

    // Act: click the "heavy" option (test id derived from Debug, lowercased)
    wrapper
        .query_selector("[data-testid=\"profile-load-heavy\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        selected.get(),
        origa::domain::DailyLoad::Heavy,
        "click must switch the selected load"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// DailyLoadList
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn daily_load_list_selected_option_marked() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected = RwSignal::new(origa::domain::DailyLoad::Medium);
        view! { <DailyLoadList selected_load=selected /> }.into_any()
    });
    tick().await;

    let medium = wrapper
        .query_selector("[data-testid=\"daily-load-option-medium\"]")
        .unwrap()
        .unwrap();
    let class = medium.get_attribute("class").unwrap_or_default();
    assert!(class.contains("selected"), "got: {class}");

    let minimal = wrapper
        .query_selector("[data-testid=\"daily-load-option-minimal\"]")
        .unwrap()
        .unwrap();
    let class = minimal.get_attribute("class").unwrap_or_default();
    assert!(!class.contains("selected"), "got: {class}");
}

#[wasm_bindgen_test]
async fn daily_load_list_click_switches_selection() {
    let wrapper = create_wrapper();
    let (set_load, get_load) = shared_cell::<RwSignal<origa::domain::DailyLoad>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new(origa::domain::DailyLoad::Light);
        set_load.set(Some(selected));
        view! { <DailyLoadList selected_load=selected /> }.into_any()
    });
    let selected = get_load.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"daily-load-option-maximum\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        selected.get(),
        origa::domain::DailyLoad::Maximum,
        "option click must switch the signal"
    );
}

fn daily_load_checked_radio_count(root: &web_sys::Element) -> u32 {
    let inputs = root
        .query_selector_all("input[type=\"radio\"][name=\"daily-load\"]")
        .unwrap();
    let mut checked = 0;
    for i in 0..inputs.length() {
        let input = inputs
            .item(i)
            .unwrap()
            .unchecked_into::<web_sys::HtmlInputElement>();
        if input.checked() {
            checked += 1;
        }
    }
    checked
}

#[wasm_bindgen_test]
async fn daily_load_list_native_radio_group() {
    let wrapper = create_wrapper();
    let (set_load, get_load) = shared_cell::<RwSignal<origa::domain::DailyLoad>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new(origa::domain::DailyLoad::Medium);
        set_load.set(Some(selected));
        view! { <DailyLoadList selected_load=selected /> }.into_any()
    });
    let selected = get_load.get().expect("captured");
    tick().await;

    let radios = wrapper
        .query_selector_all("input[type=\"radio\"][name=\"daily-load\"]")
        .unwrap();
    assert_eq!(
        radios.length(),
        6,
        "six daily-load options must be one native radio group; got {}",
        radios.length()
    );
    assert_eq!(
        daily_load_checked_radio_count(&wrapper),
        1,
        "exactly one daily-load radio must be checked"
    );
    let medium_radio = wrapper
        .query_selector("[data-testid=\"daily-load-option-medium-radio\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert!(
        medium_radio.checked(),
        "the Medium radio must be checked for the initially selected load"
    );

    // Every radio must carry its own accessible name equal to its option
    // label (2467): a screen reader steps through the group by name, so a
    // copy-pasted or missing label on any option is the same defect class
    // as in 2261 review. The mount locale is en, so the label set is exact.
    let mut aria_labels: Vec<String> = Vec::new();
    for i in 0..radios.length() {
        let input = radios
            .item(i)
            .unwrap()
            .unchecked_into::<web_sys::HtmlInputElement>();
        let aria = input.get_attribute("aria-label").unwrap_or_default();
        assert!(
            !aria.is_empty(),
            "every daily-load radio must carry a non-empty aria-label"
        );
        aria_labels.push(aria);
    }
    let mut sorted = aria_labels.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        6,
        "each of the six radios must carry a distinct accessible name; got {aria_labels:?}"
    );
    aria_labels.sort();
    assert_eq!(
        aria_labels,
        vec![
            "Balanced",
            "Insane",
            "Intensive",
            "Light",
            "Maximum",
            "Minimal"
        ],
        "accessible names must be the en option labels"
    );

    // Act: pick Heavy by clicking its row — the mark must move.
    wrapper
        .query_selector("[data-testid=\"daily-load-option-heavy\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;
    assert_eq!(selected.get(), origa::domain::DailyLoad::Heavy);
    assert_eq!(
        daily_load_checked_radio_count(&wrapper),
        1,
        "exactly one radio stays checked after picking Heavy by row"
    );
    let heavy_radio = wrapper
        .query_selector("[data-testid=\"daily-load-option-heavy-radio\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert!(
        heavy_radio.checked(),
        "the Heavy radio must be checked after picking it by row"
    );

    // Act: pick Minimal by clicking its native radio — its change must
    // drive the same signal.
    wrapper
        .query_selector("[data-testid=\"daily-load-option-minimal-radio\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;
    assert_eq!(
        selected.get(),
        origa::domain::DailyLoad::Minimal,
        "radio click must switch the signal"
    );
    assert_eq!(
        daily_load_checked_radio_count(&wrapper),
        1,
        "exactly one radio stays checked after picking Minimal by radio"
    );
}

#[wasm_bindgen_test]
async fn daily_load_list_radios_follow_option_order_with_adjacent_indicator() {
    let wrapper = create_wrapper();
    let (set_load, _get_load) = shared_cell::<RwSignal<origa::domain::DailyLoad>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new(origa::domain::DailyLoad::Light);
        set_load.set(Some(selected));
        view! { <DailyLoadList selected_load=selected /> }.into_any()
    });
    tick().await;

    // Arrow-key navigation walks the group in DOM order, so the radios
    // must appear in the option order (Minimal → Insane).
    let radios = wrapper
        .query_selector_all("input[type=\"radio\"][name=\"daily-load\"]")
        .unwrap();
    let mut testids: Vec<String> = Vec::new();
    let mut pairs: Vec<(String, String)> = Vec::new();
    for i in 0..radios.length() {
        let input = radios
            .item(i)
            .unwrap()
            .unchecked_into::<web_sys::HtmlInputElement>();
        let testid = input.get_attribute("data-testid").unwrap_or_default();
        // The accessible name must stay bound to its own option in DOM
        // order: a sorted set passes even if two labels swap places.
        pairs.push((
            testid.clone(),
            input.get_attribute("aria-label").unwrap_or_default(),
        ));
        testids.push(testid);

        // The checked dot is styled by `input:checked + .radio-box`, so
        // the indicator span must be the input's immediate next sibling
        // inside a `.radio-container` ancestor — moving either breaks
        // the visible mark without breaking the group itself.
        let sibling = input
            .next_element_sibling()
            .expect("radio indicator must follow its input");
        assert!(
            sibling.class_list().contains("radio-box"),
            "the element after {} must be the radio-box indicator",
            testids.last().map(String::as_str).unwrap_or_default()
        );
        // The CSS contract is an ancestor at any depth
        // (`.radio-container input...`), not the direct parent.
        let container = input
            .closest(".radio-container")
            .ok()
            .flatten()
            .expect("radio must sit inside a .radio-container ancestor");
        assert!(
            container.class_list().contains("radio-container"),
            "the radio row must carry the radio-container class"
        );
    }
    assert_eq!(
        testids,
        vec![
            "daily-load-option-minimal-radio",
            "daily-load-option-light-radio",
            "daily-load-option-medium-radio",
            "daily-load-option-hard-radio",
            "daily-load-option-heavy-radio",
            "daily-load-option-maximum-radio",
        ],
        "radios must follow the DailyLoad option order for arrow navigation"
    );
    assert_eq!(
        pairs,
        vec![
            (
                "daily-load-option-minimal-radio".to_string(),
                "Minimal".to_string()
            ),
            (
                "daily-load-option-light-radio".to_string(),
                "Light".to_string()
            ),
            (
                "daily-load-option-medium-radio".to_string(),
                "Balanced".to_string()
            ),
            (
                "daily-load-option-hard-radio".to_string(),
                "Intensive".to_string()
            ),
            (
                "daily-load-option-heavy-radio".to_string(),
                "Maximum".to_string()
            ),
            (
                "daily-load-option-maximum-radio".to_string(),
                "Insane".to_string()
            ),
        ],
        "each radio's accessible name must be its own option label in DOM order (en locale)"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// GroupedGrid
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn grouped_grid_renders_cards_into_level_groups_in_order() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        use crate::test_support::vocabulary_study_card;

        // Two cards bucketed into different levels (N5 first, N4 second).
        let n5 = vocabulary_study_card("ねこ");
        let n4 = vocabulary_study_card("いぬ");
        let cards = vec![n5.clone(), n4.clone()];

        let mut index = std::collections::HashMap::new();
        index.insert(*n5.card_id(), Some(origa::domain::JapaneseLevel::N5));
        index.insert(*n4.card_id(), Some(origa::domain::JapaneseLevel::N4));

        let cards = Memo::new(move |_| cards.clone());
        let level_index = Memo::new(move |_| index.clone());

        view! {
            <GroupedGrid
                cards=cards
                level_index=level_index
                grid_classes="test-grid"
                test_id_prefix="gg"
                render_card=|card: origa::domain::StudyCard| {
                    let id = card.card_id().to_string();
                    view! { <div class="stub-card" data-testid=format!("gg-card-{}", id)></div> }
                        .into_any()
                }
            />
        }
        .into_any()
    });
    tick().await;

    // Both cards rendered through the stub renderer
    let stubs = wrapper.query_selector_all(".stub-card").unwrap().length();
    assert_eq!(stubs, 2, "both cards must render; got {stubs}");

    // The N5 group section must come before the N4 section (GROUP_ORDER)
    let n5_section = wrapper
        .query_selector("[data-testid=\"gg-grid-N5\"]")
        .ok()
        .flatten()
        .expect("N5 group section must render");
    let n4_section = wrapper
        .query_selector("[data-testid=\"gg-grid-N4\"]")
        .ok()
        .flatten()
        .expect("N4 group section must render");
    assert!(
        n5_section.compare_document_position(&n4_section)
            & web_sys::Node::DOCUMENT_POSITION_FOLLOWING
            != 0,
        "N5 section must precede N4"
    );
}

#[wasm_bindgen_test]
async fn grouped_grid_empty_groups_hidden() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        use crate::test_support::vocabulary_study_card;

        let card = vocabulary_study_card("ねこ");
        let mut index = std::collections::HashMap::new();
        index.insert(*card.card_id(), Some(origa::domain::JapaneseLevel::N1));

        let cards = Memo::new(move |_| vec![card.clone()]);
        let level_index = Memo::new(move |_| index.clone());

        view! {
            <GroupedGrid
                cards=cards
                level_index=level_index
                grid_classes="test-grid"
                test_id_prefix="ge"
                render_card=|_card: origa::domain::StudyCard| {
                    view! { <div class="stub-card"></div> }.into_any()
                }
            />
        }
        .into_any()
    });
    tick().await;

    let stubs = wrapper.query_selector_all(".stub-card").unwrap().length();
    assert_eq!(stubs, 1);

    // N5..N4..N3..N2 sections stay hidden when their buckets are empty
    for level in ["N5", "N4", "N3", "N2"] {
        let section = wrapper.query_selector(&format!("[data-testid=\"ge-grid-{level}\"]"));
        assert!(
            section.is_ok_and(|s| s.is_none()),
            "empty group {level} must be hidden"
        );
    }
    assert!(
        wrapper
            .query_selector("[data-testid=\"ge-grid-N1\"]")
            .unwrap()
            .is_some(),
        "the populated N1 group must render"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// part_of_speech_label (i18n probe)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn pos_label_every_variant_yields_nonempty_string() {
    use crate::pages::lesson::pos_label::part_of_speech_label;
    use origa::domain::PartOfSpeech;

    let wrapper = create_wrapper();
    let variants = [
        PartOfSpeech::Verb,
        PartOfSpeech::Noun,
        PartOfSpeech::IAdjective,
        PartOfSpeech::NaAdjective,
        PartOfSpeech::Adverb,
        PartOfSpeech::Particle,
        PartOfSpeech::AuxiliaryVerb,
        PartOfSpeech::Pronoun,
        PartOfSpeech::ProperNoun,
        PartOfSpeech::Numeral,
        PartOfSpeech::Unspecified,
    ];
    let out = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let sink = out.clone();
    mount_with_i18n(&wrapper, move || {
        let i18n = crate::i18n::use_i18n();
        let mut acc = sink.borrow_mut();
        for pos in variants {
            acc.push(part_of_speech_label(pos, &i18n));
        }
        drop(acc);
        view! { <div></div> }.into_any()
    });
    tick().await;

    let labels = out.borrow();
    assert_eq!(labels.len(), 11);
    assert!(
        labels.iter().all(|l| !l.is_empty()),
        "every POS variant must have a localized label; got: {labels:?}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// content_sync toast helpers (i18n probe)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn sync_toast_helpers_push_expected_toast_types() {
    use crate::pages::home::content_sync::{
        show_sync_error_toast, show_sync_success_toast, show_sync_toast,
    };
    use crate::ui_components::ToastType;

    let wrapper = create_wrapper();
    let (set_state, get_state) = shared_cell::<(
        RwSignal<Vec<crate::ui_components::ToastData>>,
        crate::i18n::I18nContext<crate::i18n::Locale>,
    )>();
    mount_with_i18n(&wrapper, move || {
        // Both the signal and the i18n context must be created inside the
        // reactive scope; capture both out for the assertions.
        let toasts: RwSignal<Vec<crate::ui_components::ToastData>> = RwSignal::new(Vec::new());
        let i18n = crate::i18n::use_i18n();
        set_state.set(Some((toasts, i18n)));
        view! { <div></div> }.into_any()
    });
    let (toasts, i18n) = get_state.get().expect("captured");
    tick().await;

    // Act + Assert: running sync → info toast with the sentinel id
    show_sync_toast(toasts, i18n);
    tick().await;
    assert_eq!(toasts.get().len(), 1);
    assert_eq!(toasts.get()[0].toast_type, ToastType::Info);
    assert!(!toasts.get()[0].closable, "sync toast must not be closable");

    // Success replaces the sentinel with a closable success toast
    show_sync_success_toast(toasts, i18n);
    tick().await;
    let list = toasts.get();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].toast_type, ToastType::Success);
    assert!(list[0].closable);

    // Error removes the sync sentinel and pushes an error toast; the earlier
    // success toast stays (it is closable, dismissed by the user).
    let err = origa::domain::OrigaError::CardNotFound {
        card_id: ulid::Ulid::new(),
    };
    show_sync_error_toast(toasts, i18n, &err);
    tick().await;
    let list = toasts.get();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].toast_type, ToastType::Error);
}

// ═══════════════════════════════════════════════════════════════════════
// List-card CSS mechanisms (uwuwu#2564 phase 1)
// ═══════════════════════════════════════════════════════════════════════

fn computed_property(element: &web_sys::Element, property: &str) -> String {
    web_sys::window()
        .expect("window in browser test")
        .get_computed_style(element)
        .expect("getComputedStyle resolves")
        .expect("element has a computed style")
        .get_property_value(property)
        .expect("computed property is a string")
}

fn probe_element(wrapper: &web_sys::Element, tag: &str, class: &str) -> web_sys::Element {
    let doc = web_sys::window()
        .expect("window in browser test")
        .document()
        .expect("document exists");
    let el = doc.create_element(tag).expect("element creates");
    el.set_attribute("class", class).expect("class sets");
    wrapper.append_child(&el).expect("probe appends");
    el
}

/// The `.card-status-row` rule aligns the badge row left. The pin
/// covers the rule itself on a probe element; list consumers
/// (grammar, counters, kanji cards) are covered by their render
/// tests and frames (uwuwu#2564 phase 1).
#[wasm_bindgen_test]
async fn card_status_row_computed_justify_is_flex_start() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let row = probe_element(&wrapper, "div", "card-status-row");
    // Engines serialize the box-alignment computed value of
    // `flex-start` differently (Chrome: `flow-start`); pin the
    // start edge, not one engine's spelling.
    let justify = computed_property(&row, "justify-content");
    assert!(
        justify == "flex-start" || justify == "flow-start",
        "card-status-row must keep the badge on the left edge; got: {justify}"
    );
}

/// A ruby word is one token: it never splits across lines in prose,
/// while grammar table cells keep wrapping (uwuwu#2564 phase 1,
/// mechanism `.furigana-ruby` + `.markdown-table-scroll` exception).
#[wasm_bindgen_test]
async fn furigana_ruby_nowrap_outside_tables_only() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();

    let plain = probe_element(&wrapper, "ruby", "furigana-ruby");
    assert_eq!(
        computed_property(&plain, "white-space"),
        "nowrap",
        "a ruby token must not break between lines in prose"
    );

    let table = probe_element(&wrapper, "div", "markdown-table-scroll");
    let in_table = probe_element(&table, "ruby", "furigana-ruby");
    assert_eq!(
        computed_property(&in_table, "white-space"),
        "normal",
        "table-cell ruby chains must keep wrapping"
    );
}

fn computed_pseudo_property(element: &web_sys::Element, pseudo: &str, property: &str) -> String {
    web_sys::window()
        .expect("window in browser test")
        .get_computed_style_with_pseudo_elt(element, pseudo)
        .expect("getComputedStyle(pseudo) resolves")
        .expect("pseudo-element has a computed style")
        .get_property_value(property)
        .expect("computed property is a string")
}

/// Token popup surface/shadow layering (uwuwu#2564 phase 1): the
/// surface (paper + 1px frame) lives on ::before at z-index -1 and
/// the offset shadow on ::after at z-index -2, so the shadow can
/// never paint over the surface inside the popup's stacking context.
/// Pin on a probe element carrying the consumer class — the
/// mechanism is the stylesheet pair; popup mounting itself is
/// covered by the translator component tests.
#[wasm_bindgen_test]
async fn token_popup_surface_before_shadow_after() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let popup = probe_element(&wrapper, "div", "token-popup");
    assert_eq!(
        computed_pseudo_property(&popup, "::before", "z-index"),
        "-1",
        "the popup surface must sit on ::before behind the content"
    );
    assert_eq!(
        computed_pseudo_property(&popup, "::before", "background-color"),
        "rgb(253, 251, 247)",
        "::before must carry the paper surface (#fdfbf7)"
    );
    assert_eq!(
        computed_pseudo_property(&popup, "::after", "z-index"),
        "-2",
        "the popup shadow must sit on ::after behind the surface"
    );
    assert_eq!(
        computed_pseudo_property(&popup, "::after", "background-color"),
        "rgb(237, 232, 221)",
        "::after must carry the aged shadow fill (#ede8dd)"
    );
}

/// Feedback shadow reserve pair (uwuwu#2564 phase 1): the form keeps
/// an 8px bottom reserve for the textarea focus shadow and the
/// modal footer gives the matching 8px from its top margin, so the
/// form height does not grow on short viewports.
#[wasm_bindgen_test]
async fn feedback_shadow_reserve_pair() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let modal = probe_element(&wrapper, "div", "feedback-modal");
    let form = probe_element(&modal, "form", "feedback-form");
    let footer = probe_element(&modal, "div", "modal-footer");
    assert_eq!(
        computed_property(&form, "padding-bottom"),
        "8px",
        "the feedback form must reserve 8px for the focus shadow"
    );
    assert_eq!(
        computed_property(&footer, "margin-top"),
        "8px",
        "the feedback modal footer must free the matching 8px"
    );
}

/// Onboarding footer separator (uwuwu#2564 phase 1): the sticky
/// НАЗАД/ДАЛЕЕ bar carries a dark 1px top border, not the light one
/// that visually cut the scrolling cards.
#[wasm_bindgen_test]
async fn onboarding_actions_top_border_is_dark() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let bar = probe_element(&wrapper, "div", "onboarding-actions");
    assert_eq!(
        computed_property(&bar, "border-top-width"),
        "1px",
        "the onboarding footer must carry a 1px top border"
    );
    assert_eq!(
        computed_property(&bar, "border-top-color"),
        "rgb(26, 25, 21)",
        "the onboarding footer border must be border-dark (#1a1915)"
    );
}

/// Login legal links share the card's centered axis (uwuwu#2564
/// phase 1): scoped to [data-testid=login-card], the links align
/// center instead of hugging the left edge.
#[wasm_bindgen_test]
async fn login_legal_links_centered_in_login_card() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let card = probe_element(&wrapper, "div", "");
    card.set_attribute("data-testid", "login-card")
        .expect("testid sets");
    let links = probe_element(&card, "div", "legal-links");
    assert_eq!(
        computed_property(&links, "align-items"),
        "center",
        "login legal links must align on the centered axis"
    );
}

/// Word-detail hero hugs its word (uwuwu#2564 phase 1): width fits
/// content bounded by the container instead of stretching full-wide.
/// Chrome resolves `fit-content` to the used px width, so pin the
/// behavior — in an 800px container a one-kanji hero stays narrow —
/// rather than the keyword spelling.
#[wasm_bindgen_test]
async fn word_detail_hero_hugs_content() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let container = probe_element(&wrapper, "div", "");
    container
        .set_attribute("style", "width: 800px")
        .expect("style sets");
    let hero = probe_element(&container, "div", "word-detail-hero-card");
    hero.set_text_content(Some("私"));
    let width = computed_property(&hero, "width");
    let used: f64 = width
        .strip_suffix("px")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("hero used width must resolve to px; got: {width}"));
    assert!(
        used < 800.0,
        "the word-detail hero must hug its content, not stretch full-wide; got width: {width}"
    );
    assert_eq!(
        computed_property(&hero, "max-width"),
        "100%",
        "the word-detail hero must stay bounded by its container"
    );
}

/// No stacked divider above the kanji stroke grid (uwuwu#2564
/// phase 1): the `.kanji-writing-section` rule was removed, so the
/// section wrapper carries no top border of its own.
#[wasm_bindgen_test]
async fn kanji_writing_section_has_no_top_border() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let section = probe_element(&wrapper, "div", "kanji-writing-section");
    assert_eq!(
        computed_property(&section, "border-top-width"),
        "0px",
        "kanji-writing-section must not stack its own divider line"
    );
}
