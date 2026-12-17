//! WASM render tests for `pages/sets` components: `SetCard`, `SetWordItem`,
//! `SetsHeader` (Router-based PageHeader).

#![cfg(all(target_arch = "wasm32", test))]

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use super::header::SetsHeader;
use super::set_card::SetCard;
use super::set_word_item::SetWordItem;
use super::types::SetInfo;
use crate::test_support::{create_wrapper, mount_with_i18n, mount_with_router, shared_cell};

wasm_bindgen_test_configure!(run_in_browser);

fn sample_meta() -> origa::domain::WellKnownSetMeta {
    origa::domain::WellKnownSetMeta {
        id: "duolingo-1-1".into(),
        set_type: "duolingo".into(),
        level: origa::domain::JapaneseLevel::N5,
        title_ru: "Слова из модуля 1".into(),
        title_en: "Words from Module 1".into(),
        desc_ru: "Русское описание набора".into(),
        desc_en: "English set description".into(),
        title_ko: String::new(),
        desc_ko: String::new(),
        title_vi: String::new(),
        desc_vi: String::new(),
        word_count: 42,
    }
}

// ═══════════════════════════════════════════════════════════════════════
// set_info_from_meta (language projection)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
fn set_info_for_english_user_takes_english_title_and_description() {
    let info = super::types::set_info_from_meta(
        &sample_meta(),
        false,
        &origa::domain::NativeLanguage::English,
    );

    assert_eq!(info.title, "Words from Module 1");
    assert_eq!(info.description, "English set description");
}

#[wasm_bindgen_test]
fn set_info_for_russian_user_takes_russian_title_and_description() {
    let info = super::types::set_info_from_meta(
        &sample_meta(),
        true,
        &origa::domain::NativeLanguage::Russian,
    );

    assert_eq!(info.title, "Слова из модуля 1");
    assert_eq!(info.description, "Русское описание набора");
    assert!(info.is_imported, "imported flag must pass through");
}

fn sample_set(imported: bool) -> SetInfo {
    SetInfo {
        set_id: "set-1".into(),
        title: "Migii N5 Vocabulary".into(),
        description: "Top frequent words".into(),
        word_count: Some(42),
        set_type: "vocab".into(),
        level: origa::domain::JapaneseLevel::N5,
        is_imported: imported,
    }
}

// ═══════════════════════════════════════════════════════════════════════
// SetCard
// ══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn set_card_not_imported_shows_checkbox_and_import() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetCard
                set_info=sample_set(false)
                known_kanji=HashSet::new()
                on_import=Callback::new(|_| ())
                selected_sets=selected
                on_toggle_select=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"sets-card-item\"]")
        .unwrap()
        .unwrap();
    assert!(
        card.text_content().unwrap().contains("Migii N5 Vocabulary"),
        "title must render"
    );

    let checkbox = card.query_selector("input[type=\"checkbox\"]");
    assert!(
        checkbox.is_ok_and(|c| c.is_some()),
        "non-imported set must offer the selection checkbox"
    );
}

#[wasm_bindgen_test]
async fn set_card_imported_tag_is_default_not_olive() {
    // #2647 slice 5: «Импортирован» is a light status tag; the Olive
    // variant next to it belongs to the «Импорт» CTA only.
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetCard
                set_info=sample_set(true)
                known_kanji=HashSet::new()
                on_import=Callback::new(|_| ())
                selected_sets=selected
                on_toggle_select=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"sets-card-item\"]")
        .unwrap()
        .unwrap();
    let tags = card.query_selector_all(".tag").unwrap();
    assert!(
        tags.length() > 0,
        "imported card must render its status tag"
    );
    for i in 0..tags.length() {
        let tag = tags.get(i).unwrap().dyn_into::<web_sys::Element>().unwrap();
        let class = tag.get_attribute("class").unwrap_or_default();
        for colored in ["tag-filled", "tag-olive", "tag-terracotta", "tag-sage"] {
            assert!(
                !class.contains(colored),
                "status tag must be Default level, no {colored}; got class: {class}"
            );
        }
    }
}

#[wasm_bindgen_test]
async fn set_card_imported_hides_checkbox() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetCard
                set_info=sample_set(true)
                known_kanji=HashSet::new()
                on_import=Callback::new(|_| ())
                selected_sets=selected
                on_toggle_select=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"sets-card-item\"]")
        .unwrap()
        .unwrap();
    let checkbox = card.query_selector("input[type=\"checkbox\"]");
    assert!(
        checkbox.is_ok_and(|c| c.is_none()),
        "imported set must not offer selection"
    );
}

#[wasm_bindgen_test]
async fn set_card_selected_gets_ring_class() {
    let wrapper = create_wrapper();
    let (set_selected, get_selected) = shared_cell::<RwSignal<HashSet<String>>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new(HashSet::new());
        set_selected.set(Some(selected));
        view! {
            <SetCard
                set_info=sample_set(false)
                known_kanji=HashSet::new()
                on_import=Callback::new(|_| ())
                selected_sets=selected
                on_toggle_select=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    let selected = get_selected.get().expect("captured");
    tick().await;

    // Act: select the set
    selected.update(|s| {
        s.insert("set-1".to_string());
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"sets-card-item\"]")
        .unwrap()
        .unwrap();
    let class = card.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("ring-2"),
        "selected card must be ringed; got: {class}"
    );
}

#[wasm_bindgen_test]
async fn set_card_toggle_select_dispatches_set_id() {
    let wrapper = create_wrapper();
    let (set_toggled, get_toggled) = shared_cell::<RwSignal<Option<String>>>();
    mount_with_i18n(&wrapper, move || {
        let toggled = RwSignal::new(None);
        set_toggled.set(Some(toggled));
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetCard
                set_info=sample_set(false)
                known_kanji=HashSet::new()
                on_import=Callback::new(|_| ())
                selected_sets=selected
                on_toggle_select=Callback::new(move |id: String| toggled.set(Some(id)))
            />
        }
        .into_any()
    });
    let toggled = get_toggled.get().expect("captured");
    tick().await;

    // Act: click the checkbox
    let checkbox = wrapper
        .query_selector("[data-testid=\"sets-card-item\"] input[type=\"checkbox\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>();
    checkbox.click();
    tick().await;

    assert_eq!(
        toggled.get(),
        Some("set-1".to_string()),
        "checkbox must dispatch the set id"
    );
}

/// Irodori descriptions already carry the word count ("Слова урока 1
/// (23 слова)"), so the card's own count is hidden for that type only
/// (uwuwu#2648, audit #2564 phase 3, slice S4).
#[wasm_bindgen_test]
async fn set_card_irodori_hides_word_count() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        let mut info = sample_set(false);
        info.set_type = "Irodori".into();
        info.description = "Слова урока 1".into();
        info.word_count = Some(23);
        view! {
            <SetCard
                set_info=info
                known_kanji=HashSet::new()
                on_import=Callback::new(|_| ())
                selected_sets=selected
                on_toggle_select=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"sets-card-item\"]")
        .unwrap()
        .unwrap();
    let text = card.text_content().unwrap_or_default();
    assert!(
        text.contains("Слова урока 1"),
        "description must render; got: {text}"
    );
    assert!(
        !text.contains("23"),
        "Irodori must not show the duplicate code word count; got: {text}"
    );
}

/// The JFT badge left every set card, Irodori and other types alike
/// (uwuwu#2648, audit #2564 phase 3, slice S4).
#[wasm_bindgen_test]
async fn set_card_cards_have_no_jft_badge() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        let mut irodori = sample_set(false);
        irodori.set_type = "Irodori".into();
        let mut other = sample_set(false);
        other.set_id = "set-2".into();
        view! {
            <div>
                <SetCard
                    set_info=irodori
                    known_kanji=HashSet::new()
                    on_import=Callback::new(|_| ())
                    selected_sets=selected
                    on_toggle_select=Callback::new(|_| ())
                />
                <SetCard
                    set_info=other
                    known_kanji=HashSet::new()
                    on_import=Callback::new(|_| ())
                    selected_sets=selected
                    on_toggle_select=Callback::new(|_| ())
                />
            </div>
        }
        .into_any()
    });
    tick().await;

    assert_eq!(
        wrapper
            .query_selector_all("[data-testid=\"sets-card-item\"]")
            .unwrap()
            .length(),
        2,
        "both cards must render"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"sets-card-jft-badge\"]")
            .unwrap()
            .is_none(),
        "the JFT badge must not render on any set card (uwuwu#2648)"
    );
}

/// Every other set type keeps its code-rendered word count: its
/// description carries no count (corpus check 16.12.2026: 0 of 692).
#[wasm_bindgen_test]
async fn set_card_non_irodori_keeps_word_count() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetCard
                set_info=sample_set(false)
                known_kanji=HashSet::new()
                on_import=Callback::new(|_| ())
                selected_sets=selected
                on_toggle_select=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"sets-card-item\"]")
        .unwrap()
        .unwrap();
    let text = card.text_content().unwrap_or_default();
    assert!(
        text.contains("42"),
        "non-Irodori set must keep its word count; got: {text}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// SetWordItem
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn set_word_item_renders_word_and_known_icon() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected_words: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetWordItem
                word="ねこ".to_string()
                known_meaning=None
                outcome=origa::domain::WordImportOutcome::AlreadyExists
                selected_words=selected_words
                known_kanji=HashSet::new()
                on_toggle=Callback::new(|()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let item = wrapper
        .query_selector("[data-testid=\"sets-drawer-item\"]")
        .unwrap()
        .unwrap();
    assert!(
        item.text_content().unwrap().contains("ねこ"),
        "the word must render"
    );
    // Known words render the check-circle SVG icon (injected via inner_html)
    let svg = item.query_selector("svg");
    assert!(
        svg.is_ok_and(|s| s.is_some()),
        "status icon must render for the word"
    );
}

#[wasm_bindgen_test]
async fn set_word_item_click_row_toggles_selection() {
    let wrapper = create_wrapper();
    let (set_toggled, get_toggled) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let toggled = RwSignal::new(false);
        set_toggled.set(Some(toggled));
        let selected_words: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetWordItem
                word="いぬ".to_string()
                known_meaning=None
                outcome=origa::domain::WordImportOutcome::New
                selected_words=selected_words
                known_kanji=HashSet::new()
                on_toggle=Callback::new(move |()| toggled.set(true))
            />
        }
        .into_any()
    });
    let toggled = get_toggled.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"sets-drawer-item\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert!(toggled.get(), "row click must invoke on_toggle");
}

#[wasm_bindgen_test]
async fn set_word_item_without_dictionary_entry_does_not_toggle() {
    let wrapper = create_wrapper();
    let (set_toggled, get_toggled) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let toggled = RwSignal::new(false);
        set_toggled.set(Some(toggled));
        let selected_words: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetWordItem
                word="は".to_string()
                known_meaning=None
                outcome=origa::domain::WordImportOutcome::NoDictionaryEntry
                selected_words=selected_words
                known_kanji=HashSet::new()
                on_toggle=Callback::new(move |()| toggled.set(true))
            />
        }
        .into_any()
    });
    let toggled = get_toggled.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"sets-drawer-item\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert!(
        !toggled.get(),
        "a word without a dictionary entry must not be selectable"
    );
}

#[wasm_bindgen_test]
async fn set_word_item_known_meaning_rendered() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let selected_words: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <SetWordItem
                word="ねこ".to_string()
                known_meaning=Some("кошка".to_string())
                outcome=origa::domain::WordImportOutcome::New
                selected_words=selected_words
                known_kanji=HashSet::new()
                on_toggle=Callback::new(|()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"sets-drawer-item\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.contains("кошка"), "meaning must render; got: {text}");
}

// ═══════════════════════════════════════════════════════════════════════
// SetsHeader (Router-based PageHeader)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn sets_header_renders_title() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || view! { <SetsHeader /> }.into_any());
    tick().await;

    let header = wrapper
        .query_selector("[data-testid=\"sets-header\"]")
        .ok()
        .flatten()
        .expect("sets header root must render");
    assert!(!header.text_content().unwrap().is_empty());
}
