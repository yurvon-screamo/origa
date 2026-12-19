//! WASM render tests for `pages/words`: `WordsHeader` (Router-based,
//! modal wiring needs repository context), `VocabularyCardItem`,
//! `AnalyzedWordItem`.
//!
//! NOT TESTED HERE: `asr_provider` (Tauri-only async device-ai invoke
//! paths, no DOM), OCR/audio/anki input stages (media + ONNX + IndexedDB).

#![cfg(all(target_arch = "wasm32", test))]

use std::collections::HashSet;

use leptos::ev::MouseEvent;
use leptos::prelude::*;
use leptos::task::tick;
use origa::use_cases::AnalyzedWord;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::i18n::Locale;
use crate::loaders::example_loader::WordExample;
use crate::pages::words::WordsHeader;
use crate::pages::words::add_words_preview_modal::PreviewStage;
use crate::pages::words::add_words_preview_modal_state::addable_base_forms;
use crate::pages::words::analyzed_word_item::AnalyzedWordItem;
use crate::pages::words::image_input_stage::CameraCaptureButton;
use crate::pages::words::vocabulary_card_item::VocabularyCardItem;
use crate::pages::words::word_detail::ExampleCard;
use origa::traits::UserRepository;

use crate::pages::words::WordDetail;
use crate::repository::HybridUserRepository;
use crate::test_support::{
    SessionGuard, create_wrapper, install_session_for_user, log_corpus_skip, mount_with_i18n,
    mount_with_router, mount_with_router_and_stores, require_dead_trailbase,
    require_tokenizer_or_skip, restore_pathname, shared_cell, test_user, vocabulary_study_card,
    wait_until,
};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// WordsHeader (Router + repository context for the embedded modal)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn words_header_renders_title_and_actions() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, None, || {
        let refresh = RwSignal::new(0u32);
        view! { <WordsHeader refresh_trigger=refresh add_modal_open=RwSignal::new(false) /> }
            .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"words-add-btn\"]")
            .ok()
            .flatten()
            .is_some(),
        "words header must render the add button"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"words-sets-btn\"]")
            .ok()
            .flatten()
            .is_some(),
        "words header must render the sets button"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"words-phrases-btn\"]")
            .ok()
            .flatten()
            .is_some(),
        "words header must render the phrases button (#823)"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"words-examples-btn\"]")
            .ok()
            .flatten()
            .is_some(),
        "words header must render the examples button (#823)"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"words-title\"]")
            .ok()
            .flatten()
            .is_some_and(|t| !t.text_content().unwrap().is_empty()),
        "words header must render its title"
    );
    // The deliberate wrapped-state: below 768px the actions leave the
    // title's row and spread across their own full-width row (task
    // 20261109231359-i5xmc2d). The classes are the contract with the CSS.
    let actions = wrapper
        .query_selector("[data-testid=\"words-actions\"]")
        .ok()
        .flatten()
        .expect("words header must render the actions wrapper");
    assert!(
        actions.class_list().contains("max-md:basis-full"),
        "actions wrapper must take its own full-width row below 768px"
    );
    assert!(
        actions.class_list().contains("max-md:justify-between"),
        "actions wrapper must spread the tab strip across its row"
    );
}

/// Only the locales with wide Latin tab labels compact the strip. RU/KO
/// keep the canonical button density and the exact #932 class string.
#[wasm_bindgen_test]
fn words_actions_class_compacts_only_wide_label_locales() {
    for (locale, compact) in [
        (Locale::en, true),
        (Locale::vi, true),
        (Locale::ru, false),
        (Locale::ko, false),
    ] {
        let class = super::header::words_actions_class(locale);
        assert!(
            class.contains("max-md:basis-full") && class.contains("max-md:justify-between"),
            "locale {locale:?} must keep the deliberate two-row grid: {class}"
        );
        assert_eq!(
            class.contains("words-actions-compact"),
            compact,
            "locale {locale:?} must use the compact strip: {class}"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// VocabularyCardItem
// ═══════════════════════════════════════════════════════════════════════

/// A reversed vocabulary study card: the Japanese lives in `reverse_side`,
/// so `answer()` works without the translation dictionary.
fn reversed_study_card(japanese: &str) -> origa::domain::StudyCard {
    use origa::domain::{Card, Question, StudyCard, VocabularyCard};
    let vocab = VocabularyCard::new_with_pos(
        Question::new("translation".to_string()).unwrap(),
        None,
        Some(Question::new(japanese.to_string()).unwrap()),
    );
    StudyCard::new(Card::Vocabulary(vocab))
}

#[wasm_bindgen_test]
async fn vocabulary_card_item_renders_word_and_answer() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let card = reversed_study_card("ねこ");
        view! {
            <VocabularyCardItem
                study_card=card
                native_language=Signal::from(origa::domain::NativeLanguage::Russian)
                known_kanji=HashSet::new()
                on_open_detail_cb=Callback::new(|_| ())
                on_toggle_favorite=Callback::new(|_| ())
                on_mark_as_known=Callback::new(|_| ())
                on_delete=Callback::new(|_| ())
                is_deleting=Signal::from(false)
            />
        }
        .into_any()
    });
    tick().await;

    let item = wrapper
        .query_selector("[data-testid=\"words-card-item\"]")
        .unwrap()
        .unwrap();
    let text = item.text_content().unwrap();
    assert!(text.contains("ねこ"), "the word must render; got: {text}");
    // reverse_side answer renders as a translation item
    assert!(
        item.query_selector("[data-testid=\"words-card-translations\"]")
            .unwrap()
            .is_some(),
        "translations block must render"
    );
    assert!(
        item.query_selector("[data-testid=\"words-card-fsrs\"]")
            .unwrap()
            .is_none(),
        "FSRS metrics must not render (uwuwu#2648)"
    );
}

/// The word-card status badge sits on the left edge in its own row
/// (uwuwu#2564 phase 1), not pushed to the right with a void beside it.
#[wasm_bindgen_test]
async fn vocabulary_card_status_row_aligns_left() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let card = reversed_study_card("ねこ");
        view! {
            <VocabularyCardItem
                study_card=card
                native_language=Signal::from(origa::domain::NativeLanguage::Russian)
                known_kanji=HashSet::new()
                on_open_detail_cb=Callback::new(|_| ())
                on_toggle_favorite=Callback::new(|_| ())
                on_mark_as_known=Callback::new(|_| ())
                on_delete=Callback::new(|_| ())
                is_deleting=Signal::from(false)
            />
        }
        .into_any()
    });
    tick().await;

    let item = wrapper
        .query_selector("[data-testid=\"words-card-item\"]")
        .unwrap()
        .unwrap();
    // The status row is the first block inside .word-card-content and
    // the one carrying the status Tag — pin that row itself, not any
    // justify-start div elsewhere in the card.
    let content = item
        .query_selector(".word-card-content")
        .unwrap()
        .expect("word card content must render");
    let row = content
        .first_element_child()
        .expect("word card content must start with the status row");
    let class = row.get_attribute("class").unwrap_or_default();
    assert!(
        row.query_selector(".tag").unwrap().is_some(),
        "the first content row must carry the status tag; got class: {class}"
    );
    assert!(
        class.contains("justify-start") && class.contains("w-full"),
        "the status badge row must carry justify-start (left edge); got class: {class}"
    );
}

#[wasm_bindgen_test]
async fn vocabulary_card_item_delete_opens_confirm_modal() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let card = reversed_study_card("ねこ");
        view! {
            <VocabularyCardItem
                study_card=card
                native_language=Signal::from(origa::domain::NativeLanguage::Russian)
                known_kanji=HashSet::new()
                on_open_detail_cb=Callback::new(|_| ())
                on_toggle_favorite=Callback::new(|_| ())
                on_mark_as_known=Callback::new(|_| ())
                on_delete=Callback::new(|_| ())
                is_deleting=Signal::from(false)
            />
        }
        .into_any()
    });
    tick().await;

    // Act: click the delete action in the card's action bar
    let delete_btn = wrapper
        .query_selector("[data-testid=\"words-card-item-delete-btn\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>();
    delete_btn.click();
    tick().await;

    // Assert: the delete confirmation modal opened
    assert!(
        wrapper
            .query_selector("[data-testid=\"words-delete-modal\"]")
            .unwrap()
            .is_some(),
        "delete click must open the confirmation modal"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Add-words preview stage
// ═══════════════════════════════════════════════════════════════════════

fn add_button(wrapper: &web_sys::Element) -> web_sys::HtmlButtonElement {
    wrapper
        .query_selector("[data-testid=\"words-drawer-add-btn\"]")
        .expect("query selector must be valid")
        .expect("the preview stage must render the add button")
        .unchecked_into()
}

#[wasm_bindgen_test]
async fn add_button_is_disabled_when_the_selection_only_contains_known_words() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let selected: RwSignal<HashSet<String>> =
            RwSignal::new(HashSet::from(["食べる".to_string()]));
        view! {
            <PreviewStage
                analyzed_words=vec![analyzed_word(true, Some("есть".to_string()))]
                selected_words=selected
                known_kanji=HashSet::new()
                is_creating=RwSignal::new(false)
                on_word_toggle=Callback::new(|_| {})
                on_cancel=Callback::new(|_: MouseEvent| {})
                on_create=Callback::new(|_| {})
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        add_button(&wrapper).disabled(),
        "a known word cannot be added, so the button must be disabled"
    );
}

/// Rendering end of the analysis auto-select: `analyze_text` feeds
/// `addable_base_forms` into the selection (unit-pinned in
/// `add_words_preview_modal_state`), so a known word arrives unselected —
/// this test pins that such a selection renders unchecked with the add
/// button disabled. The no-toggle behavior of the known row itself is
/// covered by `analyzed_word_item_known_word_ignores_clicks`, the
/// end-to-end sweep by the BDD scenario «все строки без галочек».
#[wasm_bindgen_test]
async fn preview_stage_with_analysis_selection_leaves_known_word_unchecked_and_button_disabled() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let words = vec![analyzed_word(true, Some("есть".to_string()))];
        let selected: RwSignal<HashSet<String>> = RwSignal::new(addable_base_forms(&words));
        view! {
            <PreviewStage
                analyzed_words=words
                selected_words=selected
                known_kanji=HashSet::new()
                is_creating=RwSignal::new(false)
                on_word_toggle=Callback::new(|_| {})
                on_cancel=Callback::new(|_: MouseEvent| {})
                on_create=Callback::new(|_| {})
            />
        }
        .into_any()
    });
    tick().await;

    let checkbox = wrapper
        .query_selector("[data-testid=\"words-drawer-item\"] input[type=\"checkbox\"]")
        .expect("query selector must be valid")
        .expect("the known word row must render a checkbox")
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert!(
        !checkbox.checked(),
        "a known word must not be checked after analysis"
    );
    assert!(
        add_button(&wrapper).disabled(),
        "an all-known selection must leave the add button disabled"
    );
}

/// Пара «основа + い-форма» в одном вводе: счётчики модалки считают
/// семью один раз («найдено 1 / новых 1»), строка-дубль не выбирается.
#[wasm_bindgen_test]
async fn preview_stage_counts_a_family_once_and_leaves_the_duplicate_unchecked() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let mut iform = analyzed_word(false, Some("синий".to_string()));
        iform.base_form = "青い".to_string();
        let words = vec![duplicate_word("青"), iform];
        let selected: RwSignal<HashSet<String>> = RwSignal::new(addable_base_forms(&words));
        assert_eq!(
            selected.get_untracked(),
            HashSet::from(["青い".to_string()]),
            "only the canonical surface is addable"
        );
        view! {
            <PreviewStage
                analyzed_words=words
                selected_words=selected
                known_kanji=HashSet::new()
                is_creating=RwSignal::new(false)
                on_word_toggle=Callback::new(|_| {})
                on_cancel=Callback::new(|_: MouseEvent| {})
                on_create=Callback::new(|_| {})
            />
        }
        .into_any()
    });
    tick().await;

    let summary = wrapper
        .query_selector("[data-testid=\"words-drawer-preview\"]")
        .expect("query selector must be valid")
        .expect("the preview container must render");
    let text = summary.text_content().unwrap_or_default();
    // The counter noun is pluralized on master (#1119): "Found 1 word (1 new)"
    // for a single card; the older invariant form stays accepted too.
    assert!(
        text.contains("Found 1 word") && text.contains("(1 new)"),
        "the summary must count the family once, got: {text}"
    );
    let nodes = wrapper
        .query_selector_all("[data-testid=\"words-drawer-item\"] input[type=\"checkbox\"]")
        .expect("query selector must be valid");
    assert_eq!(nodes.length(), 2, "two rows render a checkbox");
    let checkboxes: Vec<web_sys::HtmlInputElement> = (0..nodes.length())
        .filter_map(|index| nodes.item(index))
        .map(|node| node.unchecked_into::<web_sys::HtmlInputElement>())
        .collect();
    assert_eq!(checkboxes.len(), 2);
    assert!(!checkboxes[0].checked(), "the duplicate row is unchecked");
    assert!(checkboxes[1].checked(), "the canonical row is checked");
}

#[wasm_bindgen_test]
async fn add_button_is_enabled_when_a_new_word_is_selected() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let selected: RwSignal<HashSet<String>> =
            RwSignal::new(HashSet::from(["食べる".to_string()]));
        view! {
            <PreviewStage
                analyzed_words=vec![analyzed_word(false, Some("есть".to_string()))]
                selected_words=selected
                known_kanji=HashSet::new()
                is_creating=RwSignal::new(false)
                on_word_toggle=Callback::new(|_| {})
                on_cancel=Callback::new(|_: MouseEvent| {})
                on_create=Callback::new(|_| {})
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        !add_button(&wrapper).disabled(),
        "a selected new word must enable the button"
    );
}

/// UX state 3 of the modal (uwuwu#1797): unchecking the last addable word
/// must re-disable the button reactively. The three static-selection tests
/// above mount with a fixed `selected_words` set; this one walks the live
/// transition — the row toggle fires `on_word_toggle` (wired like
/// `PreviewModalState::toggle_word`) and the guard must recompute.
#[wasm_bindgen_test]
async fn unchecking_the_only_addable_word_disables_the_add_button() {
    let wrapper = create_wrapper();
    let (set_selected, get_selected) = shared_cell::<RwSignal<HashSet<String>>>();
    mount_with_i18n(&wrapper, move || {
        let selected: RwSignal<HashSet<String>> =
            RwSignal::new(HashSet::from(["食べる".to_string()]));
        set_selected.set(Some(selected));
        view! {
            <PreviewStage
                analyzed_words=vec![analyzed_word(false, Some("есть".to_string()))]
                selected_words=selected
                known_kanji=HashSet::new()
                is_creating=RwSignal::new(false)
                on_word_toggle=Callback::new(move |word: String| {
                    // mirrors PreviewModalState::toggle_word
                    let mut current = selected.get();
                    if current.remove(&word) {
                        selected.set(current);
                    } else {
                        current.insert(word);
                        selected.set(current);
                    }
                })
                on_cancel=Callback::new(|_: MouseEvent| {})
                on_create=Callback::new(|_| {})
            />
        }
        .into_any()
    });
    let selected = get_selected.get().expect("captured selected signal");
    tick().await;

    assert!(
        !add_button(&wrapper).disabled(),
        "a selected addable word must keep the button enabled"
    );

    // Act: the user unchecks the only addable word by clicking its row
    wrapper
        .query_selector("[data-testid=\"words-drawer-item\"]")
        .expect("query selector must be valid")
        .expect("the preview stage must render the word row")
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    // Assert: empty selection → the button is disabled again
    assert!(
        selected.get().is_empty(),
        "the row toggle must clear the selection"
    );
    assert!(
        add_button(&wrapper).disabled(),
        "unchecking the last addable word must disable the button"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// AnalyzedWordItem
// ═══════════════════════════════════════════════════════════════════════

fn analyzed_word(known: bool, meaning: Option<String>) -> AnalyzedWord {
    AnalyzedWord {
        base_form: "食べる".to_string(),
        reading: "たべる".to_string(),
        part_of_speech: origa::domain::PartOfSpeech::Verb,
        is_known: known,
        meaning,
        is_counter: false,
        duplicate_in_selection: false,
    }
}

fn duplicate_word(base_form: &str) -> AnalyzedWord {
    AnalyzedWord {
        base_form: base_form.to_string(),
        reading: String::new(),
        part_of_speech: origa::domain::PartOfSpeech::Noun,
        is_known: false,
        meaning: Some("значение".to_string()),
        is_counter: false,
        duplicate_in_selection: true,
    }
}

#[wasm_bindgen_test]
async fn analyzed_word_counter_badge_tag_is_default_not_olive() {
    // #2647 slice 5: the counter badge is a light status tag.
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let mut word = analyzed_word(false, Some("есть".to_string()));
        word.is_counter = true;
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <AnalyzedWordItem
                analyzed_word=word
                selected_words=selected
                known_kanji=HashSet::new()
                on_toggle=Callback::new(|_| {})
            />
        }
        .into_any()
    });
    tick().await;

    let badge = wrapper
        .query_selector("[data-testid=\"analyzed-counter-badge\"]")
        .unwrap()
        .unwrap();
    let tag = badge
        .parent_element()
        .expect("badge renders inside its Tag");
    let class = tag.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("tag"),
        "badge must render inside a Tag; got: {class}"
    );
    for colored in ["tag-filled", "tag-olive", "tag-terracotta", "tag-sage"] {
        assert!(
            !class.contains(colored),
            "counter badge must be Default level, no {colored}; got class: {class}"
        );
    }
}

#[wasm_bindgen_test]
async fn analyzed_word_item_new_word_with_meaning_is_selectable() {
    let wrapper = create_wrapper();
    let (set_toggled, get_toggled) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let toggled = RwSignal::new(false);
        set_toggled.set(Some(toggled));
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <AnalyzedWordItem
                analyzed_word=analyzed_word(false, Some("есть".to_string()))
                selected_words=selected
                known_kanji=HashSet::new()
                on_toggle=Callback::new(move |()| toggled.set(true))
            />
        }
        .into_any()
    });
    let toggled = get_toggled.get().expect("captured");
    tick().await;

    let item = wrapper
        .query_selector("[data-testid=\"words-drawer-item\"]")
        .unwrap()
        .unwrap();
    let text = item.text_content().unwrap();
    assert!(text.contains("食べる"), "the word must render; got: {text}");
    assert!(
        text.contains("есть"),
        "the meaning must render; got: {text}"
    );

    // Act: click the row
    item.unchecked_into::<web_sys::HtmlElement>().click();
    tick().await;

    assert!(toggled.get(), "click must invoke on_toggle");
}

#[wasm_bindgen_test]
async fn analyzed_word_item_no_translation_word_ignores_clicks() {
    let wrapper = create_wrapper();
    let (set_toggled, get_toggled) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let toggled = RwSignal::new(false);
        set_toggled.set(Some(toggled));
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <AnalyzedWordItem
                analyzed_word=analyzed_word(false, None)
                selected_words=selected
                known_kanji=HashSet::new()
                on_toggle=Callback::new(move |()| toggled.set(true))
            />
        }
        .into_any()
    });
    let toggled = get_toggled.get().expect("captured");
    tick().await;

    // Act: click the row of a word that has no translation
    wrapper
        .query_selector("[data-testid=\"words-drawer-item\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    // Assert: the click must not toggle selection
    assert!(
        !toggled.get(),
        "no-translation word must ignore clicks (cannot be added)"
    );
}

/// Счётный суффикс-кандидат (issue #415): строка помечается бейджем типа —
/// юзер видит, что заведётся counter-карта, ещё до добавления.
#[wasm_bindgen_test]
async fn analyzed_word_item_counter_candidate_shows_type_badge() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        let mut word = analyzed_word(false, Some("длинные предметы".to_string()));
        word.is_counter = true;
        word.base_form = "本".to_string();
        word.part_of_speech = origa::domain::PartOfSpeech::Suffix;
        view! {
            <AnalyzedWordItem
                analyzed_word=word
                selected_words=selected
                known_kanji=HashSet::new()
                on_toggle=Callback::new(|_| {})
            />
        }
        .into_any()
    });
    tick().await;

    let badge = wrapper.query_selector("[data-testid=\"analyzed-counter-badge\"]");
    assert!(
        badge.is_ok_and(|b| b.is_some()),
        "the counter candidate must carry the type badge"
    );
}

#[wasm_bindgen_test]
async fn analyzed_word_item_known_word_ignores_clicks() {
    let wrapper = create_wrapper();
    let (set_toggled, get_toggled) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let toggled = RwSignal::new(false);
        set_toggled.set(Some(toggled));
        let selected: RwSignal<HashSet<String>> = RwSignal::new(HashSet::new());
        view! {
            <AnalyzedWordItem
                analyzed_word=analyzed_word(true, Some("есть".to_string()))
                selected_words=selected
                known_kanji=HashSet::new()
                on_toggle=Callback::new(move |()| toggled.set(true))
            />
        }
        .into_any()
    });
    let toggled = get_toggled.get().expect("captured");
    tick().await;

    // Act: click the row of an already-known word
    wrapper
        .query_selector("[data-testid=\"words-drawer-item\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    // Assert: the click must not toggle selection
    assert!(
        !toggled.get(),
        "known word must ignore clicks (already in the deck)"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// VocabularyCardItem: /words/:word entry point (#528)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn word_card_link_is_a_real_anchor_and_opens_detail() {
    let wrapper = create_wrapper();
    let (set_opened, get_opened) = shared_cell::<RwSignal<Option<String>>>();
    mount_with_i18n(&wrapper, move || {
        let opened = RwSignal::new(None::<String>);
        set_opened.set(Some(opened));
        let on_open = Callback::new(move |w: String| opened.set(Some(w)));
        // reversed_study_card keeps "translation" as the word surface; the
        // link test needs a real Japanese word (serde fixture, same as the
        // lesson tests) so the encoded href is meaningful.
        let card = origa::domain::StudyCard::new(
            serde_json::from_str(
                r#"{"Vocabulary":{"word":{"text":"ねこ"},"reverse_side":null,"pos":null}}"#,
            )
            .expect("deserialize vocab card fixture"),
        );
        view! {
            <VocabularyCardItem
                study_card=card
                native_language=Signal::from(origa::domain::NativeLanguage::Russian)
                on_open_detail_cb=on_open
                known_kanji=HashSet::new()
                on_toggle_favorite=Callback::new(|_| ())
                on_mark_as_known=Callback::new(|_| ())
                on_delete=Callback::new(|_| ())
                is_deleting=Signal::from(false)
            />
        }
        .into_any()
    });
    tick().await;

    let link = wrapper
        .query_selector("[data-testid=\"words-card-word-link\"]")
        .unwrap()
        .expect("word link rendered")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    // Native link semantics for a11y/middle-click: a real <a> with an
    // encoded href (not a click-only div).
    assert_eq!(
        link.tag_name().to_ascii_lowercase(),
        "a",
        "entry point must be an anchor"
    );
    assert_eq!(
        link.get_attribute("href").unwrap_or_default(),
        "/words/%E3%81%AD%E3%81%93",
        "href carries the URL-encoded word"
    );

    // A plain click upgrades to in-SPA navigation via the injected
    // callback (the router lives in the parent).
    link.click();
    tick().await;
    assert_eq!(
        get_opened.get().expect("captured").get(),
        Some("ねこ".to_string()),
        "plain click runs the SPA navigation callback"
    );
}

#[wasm_bindgen_test]
async fn word_card_link_navigates_the_router_on_click() {
    // Regression: the real WordsContent callback captured the navigator
    // INSIDE the click closure — use_navigate() outside a reactive owner
    // silently no-ops, so after prevent_default the link was dead (tap on
    // a word card did nothing). This test uses the SAME shape as the
    // production fix: capture the navigator at component scope and click
    // through a real Router, asserting the URL actually changes.
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, move || {
        let navigate = StoredValue::new(leptos_router::hooks::use_navigate());
        let on_open = Callback::new(move |w: String| {
            let path = format!(
                "/words/{}",
                percent_encoding::utf8_percent_encode(&w, percent_encoding::NON_ALPHANUMERIC)
            );
            navigate.get_value()(&path, Default::default());
        });
        let card = origa::domain::StudyCard::new(
            serde_json::from_str(
                r#"{"Vocabulary":{"word":{"text":"ねこ"},"reverse_side":null,"pos":null}}"#,
            )
            .expect("deserialize vocab card fixture"),
        );
        view! {
            <VocabularyCardItem
                study_card=card
                native_language=Signal::from(origa::domain::NativeLanguage::Russian)
                on_open_detail_cb=on_open
                known_kanji=HashSet::new()
                on_toggle_favorite=Callback::new(|_| ())
                on_mark_as_known=Callback::new(|_| ())
                on_delete=Callback::new(|_| ())
                is_deleting=Signal::from(false)
            />
        }
        .into_any()
    });
    tick().await;

    wrapper
        .query_selector("[data-testid=\"words-card-word-link\"]")
        .unwrap()
        .expect("word link rendered")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;

    let pathname = web_sys::window()
        .expect("window")
        .location()
        .pathname()
        .expect("pathname");
    let decoded = percent_encoding::percent_decode(pathname.as_bytes())
        .decode_utf8()
        .expect("utf-8 pathname")
        .to_string();
    assert_eq!(
        decoded, "/words/ねこ",
        "clicking the word link must navigate the router"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Word detail example card — the token translator wiring (#845)
// ═══════════════════════════════════════════════════════════════════════

/// The regression the word page shipped with: `TranslatorText` without a
/// language falls back to the PLAIN-TEXT render (gray, non-interactive) —
/// the owner's «нет токенайзера-переводчика» report. With the language
/// wired and the tokenizer warm, the card renders token spans; the broken
/// wiring renders the plain text even then. The tokenizer is warmed by the
/// test itself — the suite's global tokenizer state survives across tests,
/// so an inherited cold/failed state would make the post-mount phase
/// nondeterministic (v0.8.0-rc27, #876 CI flakes).
#[wasm_bindgen_test]
async fn example_card_with_wired_language_renders_translator_tokens() {
    let fixture = WordExample {
        detail: origa::dictionary::example::ExampleDetail {
            sentence_id: 1,
            text: "これはペンです。".to_string(),
            translation_en: Some("This is a pen.".to_string()),
            translation_ru: Some("Это ручка.".to_string()),
            translation_vi: None,
            translation_ko: None,
            ruby: vec![],
        },
        start: -1,
        end: -1,
    };
    let wrapper = create_wrapper();

    // Warm the tokenizer BEFORE mounting: the suite's global tokenizer
    // state (TOKENIZER_STATE / is_dictionary_loaded) survives across
    // tests, so whatever an earlier test left behind decides — after the
    // mount — whether this card settles instantly into Ready, into the
    // plain fallback (a legitimate failed-load outcome, translator.rs
    // "failed load settles on plain-text"), or hangs in WaitingDictionary.
    // Polling the transient dict-loading node under that uncertainty
    // flakes on state, not on wiring (v0.8.0-rc27 twice, #876 CI four
    // times). With the tokenizer READY up front the outcome is
    // deterministic: wired language renders token spans, the broken #845
    // wiring renders the gray plain text.
    // A runner that cannot provide the dictionary cannot observe the
    // language wiring at all — a plain render there is the legitimate
    // failed-load outcome, not the #845 regression; skip.
    if !require_tokenizer_or_skip("example card language wiring").await {
        return;
    }

    mount_with_i18n(&wrapper, || {
        view! {
            <ExampleCard
                example=fixture
                word="ペン".to_string()
                native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
            />
        }
        .into_any()
    });
    tick().await;

    // Tokenize-and-translate is still async on the first microtasks; the
    // tokenizer is warm, so the budget only covers scheduling, not a
    // real dictionary download.
    let rendered_tokens = wait_until(
        || {
            wrapper
                .query_selector(".token-word, .furigana-ruby")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(
        rendered_tokens,
        "example sentence must render translator tokens, not the no-language plain fallback (#845)"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// CameraCaptureButton (image tab camera capture, uwuwu#2486)
// ═══════════════════════════════════════════════════════════════════════

/// Regression pin for the dead "Take a photo" button: the visible control
/// sits inside the input's label, and a real nested `<button>` swallows
/// the label activation — the tap must reach the hidden capture input.
#[wasm_bindgen_test]
async fn camera_button_click_reaches_the_capture_input() {
    // Arrange
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <CameraCaptureButton on_file_change=Callback::new(|_| ()) />
        }
        .into_any()
    });
    tick().await;
    let input = wrapper
        .query_selector("[data-testid=\"image-camera-input\"]")
        .unwrap()
        .expect("the camera capture input must render");
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let clicks_in = clicks.clone();
    let spy = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
        move |ev: web_sys::Event| {
            ev.prevent_default();
            clicks_in.set(clicks_in.get() + 1);
        },
    );
    input
        .add_event_listener_with_callback("click", spy.as_ref().unchecked_ref())
        .unwrap();
    let btn = wrapper
        .query_selector("[data-testid=\"image-camera-btn\"]")
        .unwrap()
        .expect("the camera button must render")
        .unchecked_into::<web_sys::HtmlElement>();

    // Act
    btn.click();
    tick().await;

    // Assert
    assert!(
        clicks.get() >= 1,
        "clicking the camera control must activate the hidden capture input via the label (uwuwu#2486)"
    );
    drop(spy);
}

/// Contract with wry's Android file chooser: the capture branch
/// (ACTION_IMAGE_CAPTURE) is reachable only when accept contains the
/// `image/*` token — a flat png/jpeg/webp list silently degrades the
/// camera button to a gallery picker (uwuwu#2486).
#[wasm_bindgen_test]
async fn camera_input_accept_contains_the_image_wildcard_token() {
    // Arrange
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <CameraCaptureButton on_file_change=Callback::new(|_| ()) />
        }
        .into_any()
    });
    tick().await;

    // Act
    let input = wrapper
        .query_selector("[data-testid=\"image-camera-input\"]")
        .unwrap()
        .expect("the camera capture input must render");
    let accept = input.get_attribute("accept").unwrap_or_default();
    let capture = input.get_attribute("capture").unwrap_or_default();

    // Assert
    assert!(
        accept.split(',').any(|token| token.trim() == "image/*"),
        "camera input accept must contain the image/* token for the wry capture branch, got: {accept}"
    );
    assert_eq!(
        capture, "environment",
        "camera input must carry capture=environment or wry's capture branch (captureEnabled) dies silently (uwuwu#2486 review)"
    );
}

/// Tester pin (uwuwu#2486): the extracted component must forward the
/// input's `change` event to the parent handler — the click/accept
/// pins above pass even if the `on:change` wiring is dropped during a
/// later refactor of `CameraCaptureButton`, which would leave the
/// camera opening but the photo never reaching the OCR flow.
#[wasm_bindgen_test]
async fn camera_input_change_reaches_the_file_handler() {
    // Arrange
    let (set_changes, get_changes) = shared_cell::<RwSignal<u32>>();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let changes = RwSignal::new(0u32);
        set_changes.set(Some(changes));
        view! {
            <CameraCaptureButton
                on_file_change=Callback::new(move |_| changes.update(|c| *c += 1))
            />
        }
        .into_any()
    });
    let changes = get_changes.get().expect("captured changes signal");
    tick().await;
    let input = wrapper
        .query_selector("[data-testid=\"image-camera-input\"]")
        .unwrap()
        .expect("the camera capture input must render");

    // Act
    input
        .dispatch_event(&web_sys::Event::new("change").unwrap())
        .unwrap();
    tick().await;

    // Assert
    assert!(
        changes.get() >= 1,
        "a change event on the camera input must reach the parent \
         on_file_change handler (uwuwu#2486 tester pin)"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// WordDetail: disposed reads after await (origa#2833, Sentry /words
// cluster 17.12.2026, RUST-5 traits.rs:767)
// ═══════════════════════════════════════════════════════════════════════

/// Router host carrying the real `/words/:word` route (sample:
/// `KanjiDetailRouteHost`, `kanji_wasm_tests.rs`): a bare `<Router>`
/// would never feed `use_params_map` inside `WordDetail`.
#[component]
fn WordDetailRouteHost() -> impl IntoView {
    use leptos_router::components::{Route, Routes};
    use leptos_router::path;

    view! {
        <Routes fallback=|| view! { <div></div> }>
            <Route path=path!("words/:word") view=WordDetail />
        </Routes>
    }
}

/// Seeded page state holding both effect tasks of `WordDetail` in flight
/// until IDB / CDN answers arrive (origa#2833 slice 1):
/// - card effect: a saved user with a `食べる` vocabulary card plus an
///   installed session, so `get_current_user` takes the local IDB path
///   and stays pending across the unmount;
/// - examples effect: the examples index loaded and the detail cache
///   reset, so `load_word_examples` must fetch a chunk instead of
///   resolving from cache on the first poll.
struct WordDetailFixture {
    user: origa::domain::User,
    repo: HybridUserRepository,
    session: SessionGuard,
    original_path: String,
}

impl WordDetailFixture {
    /// Cleanup in the kanji sample order (`kanji_wasm_tests.rs`): restore
    /// the pathname, delete the seeded user, release the session last.
    async fn cleanup(self) {
        restore_pathname(&self.original_path);
        self.repo
            .delete(self.user.id())
            .await
            .expect("seeded user removed");
        drop(self.session);
    }
}

/// Arrange a `WordDetail` page for `食べる` (refs in the corpus index;
/// the Sentry episode word `百花` has none). Returns `None` on an
/// unseeded local corpus — the canonical `[skip]` exit of the suite
/// (`require_tokenizer_or_skip` shape); under CI an empty index panics.
async fn arrange_word_detail(username: &str) -> Option<WordDetailFixture> {
    // Arrange
    require_dead_trailbase().await;
    let mut user = test_user(username);
    let seeded = vocabulary_study_card("食べる");
    user.create_card(seeded.card().clone()).expect("seed card");
    let repo = HybridUserRepository::new();
    repo.save(&user).await.expect("seed user");
    let session = install_session_for_user(&user);

    let _ = crate::loaders::example_loader::load_examples().await;
    if origa::dictionary::example::get_word_example_refs("食べる").is_empty() {
        let message = "word detail examples index has no refs for 食べる".to_string();
        log_corpus_skip(&message);
        repo.delete(user.id()).await.expect("seeded user removed");
        drop(session);
        if option_env!("CI").is_some() {
            panic!("CI must have the examples corpus: {message}");
        }
        return None;
    }
    origa::dictionary::example::reset_example_data_for_test();

    let window = web_sys::window().expect("window");
    let original_path = window.location().pathname().unwrap_or_default();
    let encoded =
        percent_encoding::utf8_percent_encode("食べる", percent_encoding::NON_ALPHANUMERIC);
    window
        .history()
        .expect("history")
        .push_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("/words/{encoded}")),
        )
        .expect("push /words/<word>");

    Some(WordDetailFixture {
        user,
        repo,
        session,
        original_path,
    })
}

fn word_detail_present(wrapper: &web_sys::Element) -> bool {
    wrapper
        .query_selector("[data-testid=\"word-detail\"]")
        .ok()
        .flatten()
        .is_some()
}

/// The Sentry episode replayed on the real page: both effect tasks are
/// in flight (IDB read, chunk fetch) when `WordDetail` unmounts. Their
/// resumes must not read the disposed generation values — on the
/// unpatched tree the first resume panics at `traits.rs:767` and the
/// runner dies, which is the red this test pins (origa#2833 AC1).
#[wasm_bindgen_test]
async fn word_detail_unmounted_with_tasks_in_flight_does_not_read_disposed_generations() {
    // Arrange
    let Some(fixture) = arrange_word_detail("word-detail-unmount").await else {
        return;
    };
    let wrapper = create_wrapper();
    let mount = mount_with_router_and_stores(&wrapper, Some(fixture.user.clone()), || {
        view! { <WordDetailRouteHost /> }.into_any()
    });

    // Act: the pre-drop gate is DOM + microtasks only. The route view
    // (and with it the component body) is built inside the router task;
    // the `Effect::new` tasks are queued in that same build tick and
    // first polled on the next executor tick, so one extra `tick()`
    // after the DOM appears separates their first poll — tasks created
    // and pending on I/O — from the drop. No macrotask passes before
    // the drop, so neither the IDB answer nor the chunk fetch can
    // resume on any machine.
    let mut gate_iterations = 0u32;
    while gate_iterations < 200 && !word_detail_present(&wrapper) {
        tick().await;
        gate_iterations += 1;
    }
    assert!(
        word_detail_present(&wrapper),
        "word detail must appear in the DOM before the drop (gate iterations: {gate_iterations})"
    );
    tick().await;
    web_sys::console::log_1(
        &format!("[2833] word-detail gate iterations before drop: {gate_iterations}").into(),
    );
    drop(mount);

    // Post-drop window on macrotasks: the in-flight IDB and fetch tasks
    // resume inside it. No positive completion signal exists after the
    // fix (silent exit), so the window is a fixed budget — accepted
    // assumption recorded in the task plan.
    let _ = wait_until(|| false, 50, 100).await;

    // Assert: reaching this point means the runner survived both resumes.
    assert!(
        !word_detail_present(&wrapper),
        "the unmount must remove the word detail from the DOM"
    );

    fixture.cleanup().await;
}

/// AC2 live path (origa#2833): without the unmount the same arrange
/// reaches the post-await writes — the seeded card renders the action
/// bar and the fetched examples render their section.
#[wasm_bindgen_test]
async fn word_detail_mounted_renders_action_bar_and_examples_after_resolve() {
    // Arrange
    let Some(fixture) = arrange_word_detail("word-detail-live").await else {
        return;
    };
    let wrapper = create_wrapper();
    let mount = mount_with_router_and_stores(&wrapper, Some(fixture.user.clone()), || {
        view! { <WordDetailRouteHost /> }.into_any()
    });

    // Act: wait out the IDB / fetch round-trips on macrotasks — this
    // gate waits for completion, it does not race it.
    // CardActionBar renders no element with the bare test id: it derives
    // per-button ids from it. The favorite button is the observable proof
    // that study_card resolved — it renders only inside the action bar.
    let actions_ready = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"word-detail-actions-favorite-btn\"]")
                .ok()
                .flatten()
                .is_some()
        },
        50,
        100,
    )
    .await;
    assert!(
        actions_ready,
        "the seeded 食べる card must render the action bar after get_current_user resolves"
    );
    let examples_ready = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"word-detail-examples\"]")
                .ok()
                .flatten()
                .is_some()
        },
        50,
        100,
    )
    .await;
    assert!(
        examples_ready,
        "the fetched examples must render their section after load_word_examples resolves"
    );

    drop(mount);
    fixture.cleanup().await;
}
