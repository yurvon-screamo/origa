//! WASM render tests for `pages/lesson` presentational components:
//! `BinaryRatingButtons`, `RatingButtons`, `NextCardButton`,
//! `LessonCardQuestion`, `LessonProgress`, `GrammarInfoBadge`,
//! `CardAnswerDisplay`.

#![cfg(all(target_arch = "wasm32", test))]

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use super::answer_display::CardAnswerDisplay;
use super::audio_recall_card::AudioRecallCardView;
use super::binary_rating_buttons::{BinaryRatingButtons, RatingButtons};
use super::grammar_info_badge::GrammarInfoBadge;
use super::kanji_card_details::{KanjiCardDetails, RadicalDisplay};
use super::lesson_card_answer::LessonCardAnswer;
use super::lesson_card_question::LessonCardQuestion;
use super::lesson_progress::LessonProgress;
use super::next_card_button::NextCardButton;
use super::phrase_card::PhraseCardView;
use super::quiz_card::{QuizCardView, QuizVariant};
use super::quiz_options::QuizOptions;
use super::quiz_options_multi::QuizOptionsMulti;
use super::yesno_card_view::YesNoCardView;
use crate::test_support::{
    create_wrapper, mount_to_wrapper, mount_with_i18n, mount_with_router_and_stores, provide_i18n,
    shared_cell, test_user, wait_until,
};

wasm_bindgen_test_configure!(run_in_browser);

/// Носитель потока знакомства тестового контекста: один конструктор
/// на весь файл, чтобы фикстуры контекстов не расходились.
fn test_acquaintance_randomizer()
-> std::sync::Arc<std::sync::Mutex<origa::domain::LessonRandomizer>> {
    std::sync::Arc::new(std::sync::Mutex::new(
        origa::domain::LessonRandomizer::from_seed(42),
    ))
}

/// Носитель монетного потока тестового контекста (см. выше).
fn test_coin_randomizer() -> std::sync::Arc<std::sync::Mutex<origa::domain::LessonRandomizer>> {
    std::sync::Arc::new(std::sync::Mutex::new(
        origa::domain::LessonRandomizer::from_seed(42),
    ))
}

// ═══════════════════════════════════════════════════════════════════════
// uwuwu#2251: answer-screen defects (audit uwuwu#2247)
// ═══════════════════════════════════════════════════════════════════════

fn normalized_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack.match_indices(needle).count()
}

/// The struck wrong pick `index` of the quiz result, if rendered.
fn wrong_pick(wrapper: &web_sys::Element, index: usize) -> Option<web_sys::Element> {
    wrapper
        .query_selector(&format!("[data-testid=\"quiz-wrong-pick-{index}\"]"))
        .expect("selector valid")
}

/// The answer line `index` of the quiz result (the right option), if rendered.
fn correct_pick(wrapper: &web_sys::Element, index: usize) -> Option<web_sys::Element> {
    wrapper
        .query_selector(&format!("[data-testid=\"quiz-correct-pick-{index}\"]"))
        .expect("selector valid")
}

/// Whether the «Правильный ответ» label stands in the result body.
fn answer_is_labelled(wrapper: &web_sys::Element) -> bool {
    wrapper
        .query_selector("[data-testid=\"quiz-correct-answer-label\"]")
        .unwrap()
        .is_some()
}

/// The word-quiz answer body names the right option `text` inside
/// `quiz-result-body`.
fn assert_answer_body(wrapper: &web_sys::Element, index: usize, text: &str) {
    let line = correct_pick(wrapper, index)
        .unwrap_or_else(|| panic!("the answer body names the right option {index}"));
    let got = line.text_content().unwrap_or_default();
    assert!(
        got.contains(text),
        "the right option text is the answer; got: {got}"
    );
    assert!(
        result_body(wrapper, "").contains(Some(line.as_ref())),
        "the answer line lives in the result body"
    );
    assert!(
        !line.class_name().contains("quiz-wrong-pick"),
        "the answer line is not struck"
    );
}

/// No verdict strip anywhere in the subtree, on any outcome.
fn assert_no_feedback_strip(wrapper: &web_sys::Element, page: &str) {
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-feedback-strip\"]")
            .unwrap()
            .is_none(),
        "the verdict strip is gone from every lesson outcome; got: {page}"
    );
}

/// The result body marker; the multi quiz also carries `data-quiz-missed`.
fn result_body(wrapper: &web_sys::Element, page: &str) -> web_sys::Element {
    let body = wrapper
        .query_selector("[data-testid=\"quiz-result-body\"]")
        .unwrap()
        .unwrap_or_else(|| panic!("the result body must be marked; got: {page}"));
    assert!(
        body.has_attribute("data-quiz-struck"),
        "the result body carries the struck count; got: {page}"
    );
    body
}

/// No option tile of any kind survives the answer.
fn assert_no_option_tiles(wrapper: &web_sys::Element, page: &str) {
    for selector in [
        "[data-testid^=\"quiz-option-\"]",
        "[data-testid^=\"quiz-option-result-\"]",
    ] {
        assert!(
            wrapper.query_selector(selector).unwrap().is_none(),
            "the options grid gives way to the result body ({selector}); got: {page}"
        );
    }
}

// uwuwu#2994 (owner's rule): a miss shows the struck wrong pick as
// plain text, then the answer block — no tile, no strip.
#[wasm_bindgen_test]
async fn task2994_single_miss_shows_the_struck_pick_then_the_answer_block() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=single_quiz_fixture_miss()
                show_result=Signal::from(true)
                selected_option=Some(2)
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from(HashSet::new())
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert_no_option_tiles(&wrapper, &page);
    let body = result_body(&wrapper, &page);
    assert_eq!(body.get_attribute("data-quiz-struck").as_deref(), Some("1"));
    assert_eq!(body.get_attribute("data-quiz-missed").as_deref(), Some("0"));
    let pick = wrong_pick(&wrapper, 2).expect("the wrong pick is struck as plain text");
    assert!(
        pick.class_name().contains("quiz-wrong-pick"),
        "got: {}",
        pick.class_name()
    );
    assert_eq!(pick.text_content().unwrap_or_default().trim(), "いく");
    assert!(
        wrong_pick(&wrapper, 0).is_none(),
        "the right answer is not struck"
    );
    assert!(
        wrong_pick(&wrapper, 1).is_none(),
        "untouched options are not listed"
    );
    // The word card has no full-card expand: the answer body is the
    // right option, named with the «Правильный ответ» label, and it
    // stands BELOW the struck pick.
    let body = result_body(&wrapper, &page);
    assert_answer_body(&wrapper, 0, "たべる");
    assert!(
        answer_is_labelled(&wrapper),
        "a miss names the answer; got: {page}"
    );
    assert!(
        body.contains(Some(pick.as_ref())),
        "the struck pick lives in the result body"
    );
    let answer = correct_pick(&wrapper, 0).unwrap();
    let top = |el: &web_sys::Element| el.get_bounding_client_rect().top();
    assert!(
        top(&pick) < top(&answer),
        "the struck pick stands above the answer body"
    );
}

// uwuwu#2994 (owner's rule): a correct answer shows the answer block
// alone — no pick, no strike, no strip.
#[wasm_bindgen_test]
async fn task2994_single_correct_shows_the_answer_block_only() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=single_quiz_fixture_miss()
                show_result=Signal::from(true)
                selected_option=Some(0)
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from(HashSet::new())
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert_no_option_tiles(&wrapper, &page);
    result_body(&wrapper, &page);
    assert_answer_body(&wrapper, 0, "たべる");
    assert!(
        !answer_is_labelled(&wrapper),
        "a correct answer shows the answer body alone, no label; got: {page}"
    );
    assert!(wrong_pick(&wrapper, 0).is_none());
    assert!(wrong_pick(&wrapper, 2).is_none());
}

// uwuwu#2994: «не знаю» shows the answer block alone — nothing is struck.
#[wasm_bindgen_test]
async fn task2994_single_dont_know_shows_the_answer_block_unstruck() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=single_quiz_fixture_miss()
                show_result=Signal::from(true)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(true)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from(HashSet::new())
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert_no_option_tiles(&wrapper, &page);
    result_body(&wrapper, &page);
    for index in 0..3 {
        assert!(
            wrong_pick(&wrapper, index).is_none(),
            "nothing is struck on «не знаю»; pick {index}"
        );
    }
    assert_answer_body(&wrapper, 0, "たべる");
    assert!(
        answer_is_labelled(&wrapper),
        "«не знаю» names the answer; got: {page}"
    );
}

// uwuwu#2994: the question side keeps plain option buttons and carries
// no result marker.
#[wasm_bindgen_test]
async fn task2994_question_side_has_no_result_marker() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=single_quiz_fixture_miss()
                show_result=Signal::from(false)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from(HashSet::new())
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-result-body\"]")
            .unwrap()
            .is_none()
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-option-0\"]")
            .unwrap()
            .is_some()
    );
}

/// A single-choice reading quiz: option 0 is the right answer.
fn single_quiz_fixture_miss() -> origa::domain::QuizCard {
    use origa::domain::{QuizCard, QuizMode};
    QuizCard::new(
        vocab_card_fixture("食べる"),
        vec![
            origa::domain::QuizOption::new("たべる".to_string(), true, None),
            origa::domain::QuizOption::new("のむ".to_string(), false, None),
            origa::domain::QuizOption::new("いく".to_string(), false, None),
        ],
        QuizMode::Single,
    )
}

// uwuwu#2994 (owner's rule) on the listening quiz: a miss shows the
// struck wrong translation as plain text above the answer block, and the
// block names the translation of the right option (`phrase-translation`).
#[wasm_bindgen_test]
async fn task2994_phrase_miss_shows_struck_pick_then_the_translation() {
    const RIGHT: &str = "Этим летом — море!";
    const WRONG: &str = "Зимой — лыжи.";
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <PhraseCardView
                card_type=super::card_type::CardType::Phrase
                audio_file="test.opus".to_string()
                options=vec![
                    origa::domain::QuizOption::new(RIGHT.to_string(), true, None),
                    origa::domain::QuizOption::new(WRONG.to_string(), false, None),
                ]
                show_result=Signal::from(true)
                selected_option=Some(1)
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|()| ())
                dont_know_selected=false
                phrase_text=Some("今年の夏は！海！".to_string())
                known_kanji=Signal::derive(HashSet::new)
                waiting_for_next=Signal::from(false)
                on_next_card=Callback::new(|()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert_no_option_tiles(&wrapper, &page);
    result_body(&wrapper, &page);
    let pick = wrong_pick(&wrapper, 1).expect("the wrong pick is struck");
    assert!(
        pick.text_content().unwrap_or_default().contains(WRONG),
        "got: {page}"
    );
    let translation = wrapper
        .query_selector("[data-testid=\"phrase-translation\"]")
        .unwrap()
        .expect("the answer block names the translation of the right option");
    assert!(
        translation
            .text_content()
            .unwrap_or_default()
            .contains(RIGHT),
        "got: {page}"
    );
    let top = |el: &web_sys::Element| el.get_bounding_client_rect().top();
    assert!(
        top(&pick) < top(&translation),
        "the struck pick stands above the answer block"
    );
}

// Slice 2: the listening result shows neither the question instruction
// nor a second copy of the translation. The correct option text is the
// multi-sentence translation; equality is normalized visible text
// (review L1).
#[wasm_bindgen_test]
async fn task2251_phrase_result_has_no_instruction_and_translation_once() {
    const TRANSLATION: &str = "Этим летом — море! Поехали к морю!";
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <PhraseCardView
                card_type=super::card_type::CardType::Phrase
                audio_file="test.opus".to_string()
                options=vec![
                    origa::domain::QuizOption::new(TRANSLATION.to_string(), true, None),
                    origa::domain::QuizOption::new("Зимой — лыжи.".to_string(), false, None),
                ]
                show_result=Signal::from(true)
                selected_option=Some(0)
                on_select_option=Callback::new(|_: usize| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=false
                phrase_text=Some("今年の夏は！海！".to_string())
                known_kanji=Signal::derive(HashSet::new)
                waiting_for_next=Signal::from(false)
                on_next_card=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    let page = normalized_text(&wrapper.text_content().unwrap_or_default());
    assert!(
        !page.contains("Choose the correct answer:"),
        "the question instruction must not repeat on the result; got: {page}"
    );
    assert_eq!(
        count_occurrences(&page, &normalized_text(TRANSLATION)),
        1,
        "the translation must be shown exactly once; got: {page}"
    );
}

// Slice 3: on a reversed card the «Answer:» label stands over the
// Japanese answer heading (raised to H2), translations below the
// divider stay unlabeled.
#[wasm_bindgen_test]
async fn task2251_reversed_answer_label_precedes_japanese_heading() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <LessonCardAnswer
                question_text="読む".to_string()
                answer_text="читать".to_string()
                answer_translations=Some(vec!["читать".to_string()])
                answer_description=None
                is_expanded=RwSignal::new(false)
                needs_collapse=RwSignal::new(false)
                content_ref=NodeRef::new()
                on_toggle=Callback::new(|_: ()| {})
                is_kanji=false
                is_phrase=false
                is_reversed=true
                is_counter=false
                on_readings=None
                kun_readings=None
                radicals=None
                example_words=None
                grammar_info=None
                known_kanji=Signal::from(HashSet::new())
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    tick().await;
    // MarkdownText settles asynchronously (tokenizer) — wait for the
    // heading glyphs like the other answer-render tests do.
    // The Heading component always renders an <h1> element — the level
    // is the heading-hN class, so settle on the class, not the tag.
    let settled = wait_until(
        || {
            wrapper
                .query_selector(".heading-h2, .heading-h3")
                .ok()
                .flatten()
                .is_some_and(|h| h.text_content().unwrap_or_default().contains('読'))
        },
        40,
        25,
    )
    .await;
    assert!(
        settled,
        "the reversed answer heading must settle; page: {}",
        wrapper.text_content().unwrap_or_default()
    );

    let all = wrapper.query_selector_all("*").expect("all elements");
    let mut label: Option<web_sys::Element> = None;
    let mut heading: Option<web_sys::Element> = None;
    for i in 0..all.length() {
        let Some(el) = all
            .get(i)
            .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
        else {
            continue;
        };
        let text = el.text_content().unwrap_or_default();
        let trimmed = text.trim();
        if trimmed == "Answer:" {
            label = Some(el.clone());
        }
        // Furigana ruby may interleave readings between the glyphs, so
        // match the kanji and the kana separately, not the substring.
        if el.class_name().contains("heading-h") && text.contains('読') && text.contains('む') {
            heading = Some(el.clone());
        }
    }
    let label = label.expect("the Answer label must render");
    let heading = heading.expect("the Japanese answer heading must render");
    assert!(
        heading.class_name().contains("heading-h2"),
        "the reversed answer heading is H2 (heading-h2 class), like the front question; got: {}",
        heading.class_name()
    );
    // DOCUMENT_POSITION_FOLLOWING (4): the heading follows the label.
    let position = label.compare_document_position(&heading);
    assert_ne!(
        position & 4,
        0,
        "the «Answer:» label must precede the Japanese answer in the DOM"
    );
    let page = wrapper.text_content().unwrap_or_default();
    assert_eq!(
        count_occurrences(&normalized_text(&page), "Answer:"),
        1,
        "the label renders exactly once; got: {page}"
    );
}

fn yesno_statement(wrapper: &web_sys::Element) -> web_sys::Element {
    wrapper
        .query_selector("[data-testid=\"yesno-statement\"]")
        .unwrap()
        .expect("the statement must be visible on the result")
}

// Slice 4 (audit-sanctioned variant A): a correct claim stays visible
// on the result, marked ✓, not struck through.
#[wasm_bindgen_test]
async fn task2251_yesno_correct_claim_visible_with_check_mark() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(true)
                selected_answer=Some(false)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let statement = yesno_statement(&wrapper);
    let text = statement.text_content().unwrap_or_default();
    assert!(
        text.contains("✓"),
        "a correct claim carries the ✓ truth mark; got: {text}"
    );
    let style = web_sys::window()
        .unwrap()
        .get_computed_style(&statement)
        .unwrap()
        .unwrap();
    assert!(
        !style
            .get_property_value("text-decoration-line")
            .unwrap_or_default()
            .contains("line-through"),
        "a correct claim is not struck through"
    );
}

// Slice 4: a false claim stays visible, struck through with the ✕ mark.
#[wasm_bindgen_test]
async fn task2251_yesno_false_claim_struck_through_with_cross_mark() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(false)
                show_result=Signal::from(true)
                selected_answer=Some(true)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let statement = yesno_statement(&wrapper);
    let text = statement.text_content().unwrap_or_default();
    assert!(
        text.contains("✕"),
        "a false claim carries the ✕ mark; got: {text}"
    );
    let style = web_sys::window()
        .unwrap()
        .get_computed_style(&statement)
        .unwrap()
        .unwrap();
    assert!(
        style
            .get_property_value("text-decoration-line")
            .unwrap_or_default()
            .contains("line-through"),
        "a false claim is struck through"
    );
}

// Slice 5 (class contract; geometry is proven in the shots scenario):
// the radicals row stacks on mobile and the chip aligns to the top.
#[wasm_bindgen_test]
async fn task2251_radicals_row_stacks_on_mobile_and_chip_aligns_top() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <KanjiCardDetails
                kanji="私".to_string()
                name="я".to_string()
                radicals=Some(vec![RadicalDisplay {
                    symbol: '禾',
                    name: "зерно".to_string(),
                    description: "растение с колосьями".to_string(),
                }])
                example_words=None
                on_readings=None
                kun_readings=None
                known_kanji=Signal::derive(HashSet::new)
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    tick().await;

    wrapper
        .query_selector("[data-testid=\"kanji-details-toggle\"]")
        .unwrap()
        .expect("details toggle must render")
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    let divs = wrapper.query_selector_all("div").unwrap();
    let mut row: Option<web_sys::Element> = None;
    let mut chip: Option<web_sys::Element> = None;
    for i in 0..divs.length() {
        let Some(el) = divs
            .get(i)
            .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
        else {
            continue;
        };
        let class = el.class_name();
        let text = el.text_content().unwrap_or_default();
        if row.is_none() && class.contains("flex") && text.contains("禾") {
            row = Some(el.clone());
        }
        if chip.is_none()
            && class.contains("flex")
            && class.contains("px-2")
            && text.contains("禾")
            && text.contains("зерно")
        {
            chip = Some(el);
        }
    }
    let row = row.expect("the radicals row must render");
    let row_class = row.class_name();
    assert!(
        row_class.contains("flex-col") && row_class.contains("sm:flex-row"),
        "the radicals row stacks below sm and rows from sm up; got class: {row_class}, page: {page}"
    );

    let chip = chip.expect("the radical chip must render");
    let chip_class = chip.class_name();
    assert!(
        chip_class.contains("items-start") && !chip_class.contains("items-center"),
        "the radical chip aligns the glyph to the top; got class: {chip_class}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// uwuwu#2251 tester pins: the opposite (question / normal-card) sides
// of the 2251 guards — the developer tests pin the result sides only.
// ═══════════════════════════════════════════════════════════════════════

// Slice 2 mirror: hiding the instruction on the result must not hide
// it on the question side, where it tells the learner what to do.
#[wasm_bindgen_test]
async fn task2251_tester_phrase_question_side_keeps_instruction() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <PhraseCardView
                card_type=super::card_type::CardType::Phrase
                audio_file="test.opus".to_string()
                options=vec![
                    origa::domain::QuizOption::new("Этим летом — море!".to_string(), true, None),
                ]
                show_result=Signal::from(false)
                selected_option=None
                on_select_option=Callback::new(|_: usize| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=false
                phrase_text=Some("今年の夏は！海！".to_string())
                known_kanji=Signal::derive(HashSet::new)
                waiting_for_next=Signal::from(false)
                on_next_card=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    let page = normalized_text(&wrapper.text_content().unwrap_or_default());
    assert_eq!(
        count_occurrences(&page, "Choose the correct answer:"),
        1,
        "the question instruction must render once on the question side; got: {page}"
    );
}

// Slice 4 mirror: the truth mark and strikethrough are result-side
// reveals — on the question side either would leak the answer before
// the learner responds.
#[wasm_bindgen_test]
async fn task2251_tester_yesno_question_side_has_no_truth_leak() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(false)
                show_result=Signal::from(false)
                selected_answer=None
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let statement = yesno_statement(&wrapper);
    let text = statement.text_content().unwrap_or_default();
    assert!(
        !text.contains('✓') && !text.contains('✕'),
        "no truth mark may show before answering; got: {text}"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"yesno-truth-mark\"]")
            .unwrap()
            .is_none(),
        "the truth-mark element must not render on the question side"
    );
    let style = web_sys::window()
        .unwrap()
        .get_computed_style(&statement)
        .unwrap()
        .unwrap();
    assert!(
        !style
            .get_property_value("text-decoration-line")
            .unwrap_or_default()
            .contains("line-through"),
        "the claim must not be struck through before answering"
    );
}

// Slice 3 mirror: the normal (non-reversed) card keeps its original
// contract — the Japanese word heading stays H3 above the divider
// and the «Answer:» label stands under the divider over the
// translations, exactly once. Moving the label for the reversed
// card must not break or duplicate it here.
#[wasm_bindgen_test]
async fn task2251_tester_normal_answer_label_stays_under_divider() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <LessonCardAnswer
                question_text="ねこ".to_string()
                answer_text="кошка".to_string()
                answer_translations=Some(vec!["кошка".to_string()])
                answer_description=None
                is_expanded=RwSignal::new(false)
                needs_collapse=RwSignal::new(false)
                content_ref=NodeRef::new()
                on_toggle=Callback::new(|_: ()| {})
                is_kanji=false
                is_phrase=false
                is_reversed=false
                is_counter=false
                on_readings=None
                kun_readings=None
                radicals=None
                example_words=None
                grammar_info=None
                known_kanji=Signal::from(HashSet::new())
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    tick().await;
    let settled = wait_until(
        || {
            wrapper
                .query_selector(".heading-h2, .heading-h3")
                .ok()
                .flatten()
                .is_some_and(|h| h.text_content().unwrap_or_default().contains('ね'))
        },
        40,
        25,
    )
    .await;
    assert!(
        settled,
        "the normal answer heading must settle; page: {}",
        wrapper.text_content().unwrap_or_default()
    );

    let all = wrapper.query_selector_all("*").expect("all elements");
    let mut label: Option<web_sys::Element> = None;
    let mut heading: Option<web_sys::Element> = None;
    for i in 0..all.length() {
        let Some(el) = all
            .get(i)
            .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
        else {
            continue;
        };
        let text = el.text_content().unwrap_or_default();
        if text.trim() == "Answer:" {
            label = Some(el.clone());
        }
        if el.class_name().contains("heading-h") && text.contains('ね') {
            heading = Some(el.clone());
        }
    }
    let label = label.expect("the Answer label must render on a normal card");
    let heading = heading.expect("the Japanese word heading must render");
    assert!(
        heading.class_name().contains("heading-h3"),
        "the normal answer heading stays H3; got: {}",
        heading.class_name()
    );
    let position = heading.compare_document_position(&label);
    assert_ne!(
        position & 4,
        0,
        "on a normal card the label follows the heading (under the divider)"
    );
    let page = normalized_text(&wrapper.text_content().unwrap_or_default());
    assert_eq!(
        count_occurrences(&page, "Answer:"),
        1,
        "the label renders exactly once on a normal card; got: {page}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// KanjiCardDetails: radical translation degradation
// ═══════════════════════════════════════════════════════════════════════

/// A radical whose localized name/description are empty strings ("no
/// translation for this language yet" — see `RadicalInfo::name`) must
/// degrade to the bare symbol: no blank muted text nodes may render.
#[wasm_bindgen_test]
async fn kanji_card_details_hides_empty_radical_translation() {
    let wrapper = create_wrapper();
    let (set_more_label, get_more_label) = shared_cell::<String>();
    mount_with_i18n(&wrapper, move || {
        let i18n = crate::i18n::use_i18n();
        // The details toggle is unlabelled by test id; identify it by its
        // localized "more details" label taken from the same i18n context
        // instead of grabbing the first button in the DOM.
        set_more_label.set(Some(
            crate::i18n::td_string!(i18n.get_locale_untracked(), common.more_details).to_string(),
        ));
        let radicals = vec![
            RadicalDisplay {
                symbol: '日',
                name: "Sun".to_string(),
                description: "The sun radical".to_string(),
            },
            RadicalDisplay {
                symbol: '山',
                name: String::new(),
                description: String::new(),
            },
        ];
        view! {
            <KanjiCardDetails
                kanji="明".to_string()
                name="bright".to_string()
                radicals=Some(radicals)
                example_words=None
                on_readings=None
                kun_readings=None
                known_kanji=Signal::from(HashSet::new())
                native_language=origa::domain::NativeLanguage::English
            />
        }
        .into_any()
    });
    let more_label = get_more_label.take().expect("label captured");
    tick().await;

    // Expand the details section: find the toggle by its localized label.
    let buttons = wrapper.query_selector_all("button").unwrap();
    let toggle = (0..buttons.length())
        .filter_map(|index| buttons.get(index))
        .find(|node| {
            node.dyn_ref::<web_sys::Element>()
                .is_some_and(|el| el.text_content().as_deref() == Some(more_label.as_str()))
        })
        .expect("the more-details toggle must render");
    toggle
        .dyn_into::<web_sys::HtmlElement>()
        .expect("toggle is an element")
        .click();
    tick().await;

    let text = wrapper.text_content().unwrap_or_default();
    assert!(text.contains('日'), "the bare radical symbol must render");
    assert!(
        text.contains('山'),
        "the untranslated radical symbol must render"
    );
    assert!(
        text.contains("Sun"),
        "the translated radical name must render"
    );

    let muted_nodes = wrapper
        .query_selector_all(".text-muted-foreground")
        .unwrap();
    for index in 0..muted_nodes.length() {
        let node = muted_nodes.get(index).expect("index within bounds");
        let muted_text = node
            .dyn_into::<web_sys::Element>()
            .expect("node is an element")
            .text_content()
            .unwrap_or_default();
        assert_ne!(
            muted_text.trim(),
            "",
            "no blank muted text nodes may render for untranslated radicals"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// BinaryRatingButtons / RatingButtons preset
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn rating_buttons_click_dispatches_rating() {
    let wrapper = create_wrapper();
    let (set_rating, get_rating) = shared_cell::<RwSignal<Option<origa::domain::Rating>>>();
    mount_with_i18n(&wrapper, move || {
        let rating = RwSignal::new(None);
        set_rating.set(Some(rating));
        let on_rate = Callback::new(move |r: origa::domain::Rating| rating.set(Some(r)));
        view! { <RatingButtons on_rate /> }.into_any()
    });
    let rating = get_rating.get().expect("captured");
    tick().await;

    // Act: click "Again"
    wrapper
        .query_selector("[data-testid=\"lesson-rating-btn-again\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        rating.get(),
        Some(origa::domain::Rating::Again),
        "Again click must dispatch Rating::Again"
    );

    // Act: click "Good"
    wrapper
        .query_selector("[data-testid=\"lesson-rating-btn-good\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        rating.get(),
        Some(origa::domain::Rating::Good),
        "Good click must dispatch Rating::Good"
    );
}

#[wasm_bindgen_test]
async fn rating_buttons_disabled_state_blocks_click() {
    let wrapper = create_wrapper();
    let (set_rating, get_rating) = shared_cell::<RwSignal<Option<origa::domain::Rating>>>();
    mount_with_i18n(&wrapper, move || {
        let rating = RwSignal::new(None);
        set_rating.set(Some(rating));
        let on_rate = Callback::new(move |r: origa::domain::Rating| rating.set(Some(r)));
        view! { <RatingButtons on_rate disabled=Signal::from(true) /> }.into_any()
    });
    let rating = get_rating.get().expect("captured");
    tick().await;

    let again = wrapper
        .query_selector("[data-testid=\"lesson-rating-btn-again\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(again.disabled(), "disabled prop must disable the buttons");

    again.click();
    tick().await;

    assert!(
        rating.get().is_none(),
        "disabled button must not dispatch a rating"
    );
}

#[wasm_bindgen_test]
async fn binary_rating_buttons_custom_props_surface_and_dispatch() {
    let wrapper = create_wrapper();
    let (set_rating, get_rating) = shared_cell::<RwSignal<Option<origa::domain::Rating>>>();
    mount_with_i18n(&wrapper, move || {
        let rating = RwSignal::new(None);
        set_rating.set(Some(rating));
        let on_rate = Callback::new(move |r: origa::domain::Rating| rating.set(Some(r)));
        // The RatingButtons preset feeds BinaryRatingButtons; the custom
        // label/hint props must surface verbatim (configurability contract
        // of the shared binary row).
        view! {
            <BinaryRatingButtons
                left_label="Не помню".to_string()
                right_label="Помню".to_string()
                left_test_id="custom-left-btn"
                right_test_id="custom-right-btn"
                left_hint="[1]"
                right_hint="[2] / Пробел"
                on_left=Callback::new(move |_| on_rate.run(origa::domain::Rating::Again))
                on_right=Callback::new(move |_| on_rate.run(origa::domain::Rating::Good))
            />
        }
        .into_any()
    });
    let rating = get_rating.get().expect("captured");
    tick().await;

    let left = wrapper
        .query_selector("[data-testid=\"custom-left-btn\"]")
        .unwrap()
        .unwrap();
    assert!(
        left.text_content().unwrap().contains("Не помню"),
        "custom left label must render"
    );

    wrapper
        .query_selector("[data-testid=\"custom-right-btn\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        rating.get(),
        Some(origa::domain::Rating::Good),
        "custom right button must dispatch"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// NextCardButton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn next_card_button_click_dispatches() {
    let wrapper = create_wrapper();
    let (set_called, get_called) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let called = RwSignal::new(false);
        set_called.set(Some(called));
        view! { <NextCardButton on_next_card=Callback::new(move |()| called.set(true)) /> }
            .into_any()
    });
    let called = get_called.get().expect("captured");
    tick().await;

    assert!(!called.get());

    wrapper
        .query_selector("[data-testid=\"lesson-card-next-btn\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert!(called.get(), "next click must invoke the callback");
}

// ═══════════════════════════════════════════════════════════════════════
// LessonCardQuestion
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn lesson_card_question_text_shows_show_answer_button() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <LessonCardQuestion
                question_text="たべもの".to_string()
                kanji=None
                is_reversed=false
                on_show_answer=Callback::new(|()| {})
                known_kanji=Signal::derive(HashSet::new)
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"lesson-show-answer-btn\"]")
        .unwrap()
        .unwrap();
    let text = btn.text_content().unwrap();
    assert!(!text.is_empty(), "show-answer label must render");

    let page = wrapper.text_content().unwrap();
    assert!(
        page.contains("たべもの"),
        "question text must render; got: {page}"
    );
}

#[wasm_bindgen_test]
async fn lesson_card_question_show_answer_click_dispatches() {
    let wrapper = create_wrapper();
    let (set_shown, get_shown) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let shown = RwSignal::new(false);
        set_shown.set(Some(shown));
        view! {
            <LessonCardQuestion
                question_text="ねこ".to_string()
                kanji=None
                is_reversed=false
                on_show_answer=Callback::new(move |()| shown.set(true))
                known_kanji=Signal::derive(HashSet::new)
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    let shown = get_shown.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"lesson-show-answer-btn\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert!(shown.get(), "show-answer click must invoke the callback");
}

/// uwuwu#1705: the phrase question and its answer must render one reading.
/// The precomputed entry deliberately carries conflicting sources — the
/// JmdictFurigana lemma reading (むご) in spans and the contextual token
/// reading (ヒドク) the answer side uses.
#[wasm_bindgen_test]
async fn phrase_question_and_answer_render_the_same_reading() {
    use origa::domain::{
        PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
        reset_precomputed_store,
    };

    const TEXT: &str = "酷くない！";
    install_precomputed_entry(
        TEXT,
        PrecomputedEntry {
            furigana_spans: vec![origa::domain::AnnotatedSpan {
                text: "酷く".to_string(),
                reading: Some("むごい".to_string()),
                reading_spans: vec![origa::dictionary::furigana_dict::ReadingSpan {
                    start_index: 0,
                    end_index: 0,
                    text: "むご".to_string(),
                }],
            }],
            tokens: vec![
                PrecomputedToken {
                    surface: "酷く".to_string(),
                    base: "酷い".to_string(),
                    reading: "ヒドク".to_string(),
                    pos: PartOfSpeech::PreNounAdjectival,
                },
                PrecomputedToken {
                    surface: "ない".to_string(),
                    base: "無い".to_string(),
                    reading: "ナイ".to_string(),
                    pos: PartOfSpeech::IAdjective,
                },
                PrecomputedToken {
                    surface: "！".to_string(),
                    base: "！".to_string(),
                    reading: "！".to_string(),
                    pos: PartOfSpeech::Symbol,
                },
            ],
        },
    );

    let question = create_wrapper();
    mount_with_i18n(&question, || {
        view! {
            <LessonCardQuestion
                question_text=TEXT.to_string()
                kanji=None
                is_reversed=false
                is_phrase=true
                on_show_answer=Callback::new(|()| {})
                known_kanji=Signal::derive(HashSet::new)
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    tick().await;
    let question_reading = question
        .query_selector("rt")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();

    let answer = create_wrapper();
    mount_with_i18n(&answer, || {
        // TranslatorText reads the target language from LessonContext when
        // no explicit prop is passed — the real lesson shell provides it.
        provide_context(lesson_context());
        view! {
            <LessonCardAnswer
                question_text=TEXT.to_string()
                answer_text="Это несправедливо!".to_string()
                answer_translations=None
                answer_description=None
                is_expanded=RwSignal::new(true)
                needs_collapse=RwSignal::new(false)
                content_ref=NodeRef::new()
                on_toggle=Callback::new(|_: ()| {})
                is_kanji=false
                is_phrase=true
                is_reversed=false
                is_counter=false
                on_readings=None
                kun_readings=None
                radicals=None
                example_words=None
                grammar_info=None
                known_kanji=Signal::from(HashSet::new())
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    let settled = wait_until(
        || answer.query_selector("rt").ok().flatten().is_some(),
        40,
        25,
    )
    .await;
    assert!(settled, "answer translator must settle");
    let answer_reading = answer
        .query_selector("rt")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();

    assert_eq!(question_reading, "ヒドク");
    assert_eq!(answer_reading, "ヒドク");

    // Control: without the opt-in prop the spans-first path is unchanged.
    let plain = create_wrapper();
    mount_with_i18n(&plain, || {
        view! {
            <LessonCardQuestion
                question_text=TEXT.to_string()
                kanji=None
                is_reversed=false
                on_show_answer=Callback::new(|()| {})
                known_kanji=Signal::derive(HashSet::new)
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    tick().await;
    assert_eq!(
        plain
            .query_selector("rt")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "ムゴ"
    );
    reset_precomputed_store();
}

// ═══════════════════════════════════════════════════════════════════════
// LessonHeader: an empty queue must not report progress (uwuwu#1939)
// ═══════════════════════════════════════════════════════════════════════

mod header_progress_visibility {
    use super::*;
    use crate::pages::lesson::acquaintance_state::{
        AcquaintanceContext, AcquaintanceStage, AcquaintanceState,
    };
    use crate::pages::lesson::header::LessonHeader;
    use crate::pages::lesson::lesson_state::LessonState;
    use origa::domain::{AcquaintanceHand, CardType, LessonCard, LessonCardView};
    use ulid::Ulid;

    fn acq_context() -> AcquaintanceContext {
        let state = RwSignal::new(AcquaintanceState::default());
        state.update(|s| {
            s.stage = AcquaintanceStage::Training;
            s.hand = Some(
                AcquaintanceHand::new(vec![(Ulid::new(), CardType::Vocabulary)])
                    .expect("one-card hand"),
            );
        });
        AcquaintanceContext {
            repository: crate::repository::HybridUserRepository::new(),
            state,
            slides: RwSignal::new(Vec::new()),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            current_card: RwSignal::new(None),
            showing_answer: RwSignal::new(false),
            audio_front: RwSignal::new(false),
            acquaintance_randomizer: test_acquaintance_randomizer(),
            coin_randomizer: test_coin_randomizer(),
        }
    }

    async fn mount_header(
        state: LessonState,
        hand: Option<AcquaintanceContext>,
        is_completed: bool,
    ) -> (
        web_sys::Element,
        leptos::mount::UnmountHandle<leptos::tachys::view::any_view::AnyViewState>,
    ) {
        let wrapper = create_wrapper();
        let lesson_ctx = crate::pages::lesson::LessonContext {
            repository: crate::repository::HybridUserRepository::new(),
            lesson_state: RwSignal::new(state),
            is_completed: RwSignal::new(is_completed),
            reload_trigger: RwSignal::new(0),
            is_muted: RwSignal::new(false),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            audio_mode_active: Memo::new(|_| false),
        };
        let mount =
            mount_with_router_and_stores(&wrapper, Some(test_user("header-progress")), move || {
                provide_context(lesson_ctx.clone());
                if let Some(hand) = hand.clone() {
                    provide_context(hand);
                }
                view! { <LessonHeader /> }.into_any()
            });
        tick().await;
        (wrapper, mount)
    }

    #[wasm_bindgen_test]
    async fn empty_lesson_hides_progress_and_the_hand_strip() {
        let (wrapper, _mount) = mount_header(LessonState::default(), None, false).await;
        for test_id in ["lesson-progress-text", "acquaintance-strip"] {
            assert!(
                wrapper
                    .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                    .unwrap()
                    .is_none(),
                "{test_id} must not render for an empty queue without a hand"
            );
        }
    }

    // Mute/report act on the current showing (uwuwu#2648): absent on an
    // empty queue with no hand and on a completed lesson, present on an
    // active lesson and during the acquaintance hand.
    #[wasm_bindgen_test]
    async fn empty_lesson_hides_mute_and_report() {
        let (wrapper, _mount) = mount_header(LessonState::default(), None, false).await;
        for test_id in ["lesson-mute-btn", "lesson-report-btn"] {
            assert!(
                wrapper
                    .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                    .unwrap()
                    .is_none(),
                "{test_id} must not render when there is nothing to act on"
            );
        }
    }

    #[wasm_bindgen_test]
    async fn completed_lesson_hides_mute_and_report() {
        let mut state = LessonState::default();
        let id = Ulid::new();
        state.card_ids.push(id);
        state.cards.insert(
            id,
            LessonCard::new(
                id,
                LessonCardView::Normal(vocab_card_fixture("温度")),
                false,
            ),
        );
        let (wrapper, _mount) = mount_header(state, None, true).await;
        for test_id in ["lesson-mute-btn", "lesson-report-btn"] {
            assert!(
                wrapper
                    .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                    .unwrap()
                    .is_none(),
                "{test_id} must not render on a completed lesson"
            );
        }
    }

    #[wasm_bindgen_test]
    async fn active_lesson_keeps_mute_and_report() {
        let mut state = LessonState::default();
        let id = Ulid::new();
        state.card_ids.push(id);
        state.cards.insert(
            id,
            LessonCard::new(
                id,
                LessonCardView::Normal(vocab_card_fixture("温度")),
                false,
            ),
        );
        let (wrapper, _mount) = mount_header(state, None, false).await;
        for test_id in ["lesson-mute-btn", "lesson-report-btn"] {
            assert!(
                wrapper
                    .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                    .unwrap()
                    .is_some(),
                "{test_id} must render on an active lesson; DOM: {}",
                wrapper.inner_html()
            );
        }
    }

    #[wasm_bindgen_test]
    async fn active_hand_keeps_mute_and_report_on_empty_queue() {
        let (wrapper, _mount) =
            mount_header(LessonState::default(), Some(acq_context()), false).await;
        for test_id in ["lesson-mute-btn", "lesson-report-btn"] {
            assert!(
                wrapper
                    .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                    .unwrap()
                    .is_some(),
                "{test_id} must render during the acquaintance hand (audio presentations play)"
            );
        }
    }

    #[wasm_bindgen_test]
    async fn non_empty_lesson_keeps_the_common_counter() {
        let mut state = LessonState::default();
        let id = Ulid::new();
        state.card_ids.push(id);
        state.cards.insert(
            id,
            LessonCard::new(
                id,
                LessonCardView::Normal(vocab_card_fixture("温度")),
                false,
            ),
        );
        let (wrapper, _mount) = mount_header(state, None, false).await;
        assert!(
            wrapper
                .query_selector("[data-testid=\"lesson-progress-text\"]")
                .unwrap()
                .is_some(),
            "a non-empty lesson must keep the common counter; DOM: {}",
            wrapper.inner_html()
        );
    }

    #[wasm_bindgen_test]
    async fn empty_queue_with_active_hand_keeps_the_hand_strip() {
        let (wrapper, _mount) =
            mount_header(LessonState::default(), Some(acq_context()), false).await;
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-strip\"]")
                .unwrap()
                .is_some(),
            "the hand strip owns the header while the hand is active, even with an empty queue; DOM: {}",
            wrapper.inner_html()
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"lesson-progress-text\"]")
                .unwrap()
                .is_none(),
            "the common counter must not compete with the hand strip"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// LessonProgress
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn lesson_progress_simple_total_label() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <LessonProgress
                current=Signal::from(3usize)
                total=Signal::from(10usize)
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap();
    assert!(text.contains("3/10"), "plain counter label; got: {text}");
}

#[wasm_bindgen_test]
async fn lesson_progress_with_core_count_splits_label() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <LessonProgress
                current=Signal::from(5usize)
                total=Signal::from(12usize)
                core_count=Signal::from(8usize)
            />
        }
        .into_any()
    });
    tick().await;

    // 5 of 8 core + 0 of 4 phrase
    let text = wrapper.text_content().unwrap();
    assert!(text.contains("5/8 + 0/4"), "split label; got: {text}");
}

#[wasm_bindgen_test]
async fn lesson_progress_reactive_current_updates_label() {
    let wrapper = create_wrapper();
    let (set_current, get_current) = shared_cell::<RwSignal<usize>>();
    mount_to_wrapper(&wrapper, move || {
        let current = RwSignal::new(1usize);
        set_current.set(Some(current));
        view! {
            <LessonProgress
                current=Signal::from(current)
                total=Signal::from(4usize)
            />
        }
        .into_any()
    });
    let current = get_current.get().expect("captured");
    tick().await;

    assert!(
        wrapper.text_content().unwrap().contains("1/4"),
        "initial label"
    );

    current.set(3);
    tick().await;

    assert!(
        wrapper.text_content().unwrap().contains("3/4"),
        "label must track the current signal"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// GrammarInfoBadge
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn grammar_info_badge_leads_with_meaning_and_trails_pattern() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <GrammarInfoBadge
                pattern="〜なければならない".to_string()
                meaning="Долженствование".to_string()
            />
        }
        .into_any()
    });
    tick().await;

    let tag = wrapper
        .query_selector("span.tag")
        .ok()
        .flatten()
        .expect("badge must render as a Tag");
    let text = tag.text_content().unwrap();
    assert!(
        text.contains("Долженствование"),
        "badge must lead with the localized meaning; got: {text}"
    );
    assert!(
        text.contains("〜なければならない"),
        "badge must trail with the pattern; got: {text}"
    );
    let meaning_first = text.find("Долженствование").unwrap();
    let pattern_pos = text.find("〜なければならない").unwrap();
    assert!(
        meaning_first < pattern_pos,
        "meaning must precede the pattern in the badge"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// CardAnswerDisplay
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn card_answer_display_translations_render_flow() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <CardAnswerDisplay
                translations=Signal::derive(|| Some(vec!["кошка".to_string(), "кот".to_string()]))
                description=Signal::derive(|| None::<String>)
                text=Signal::derive(String::new)
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let items = wrapper
        .query_selector_all(".lesson-answer li")
        .unwrap()
        .length();
    assert_eq!(
        items, 0,
        "two translations → flow text, not list items; got {items}"
    );
    let text = wrapper
        .query_selector(".lesson-answer .word-translations-text")
        .unwrap()
        .expect("flow text element must exist")
        .text_content()
        .unwrap_or_default();
    assert_eq!(text, "кошка, кот");
}

#[wasm_bindgen_test]
async fn card_answer_display_text_fallback_renders_markdown() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <CardAnswerDisplay
                translations=Signal::derive(|| None::<Vec<String>>)
                description=Signal::derive(|| None::<String>)
                text=Signal::derive(|| "**bold** answer".to_string())
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector(".lesson-answer")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("<strong>bold</strong>"),
        "text fallback must render markdown; got: {html}"
    );
}

#[wasm_bindgen_test]
async fn card_answer_display_translations_are_centered() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <CardAnswerDisplay
                translations=Signal::derive(|| Some(vec!["кошка".to_string()]))
                description=Signal::derive(|| None::<String>)
                text=Signal::derive(String::new)
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let class_name = wrapper
        .query_selector(".lesson-answer")
        .unwrap()
        .unwrap()
        .get_attribute("class")
        .unwrap_or_default();
    assert!(
        !class_name.contains("text-left"),
        "answer block must match the centered card layout; got classes: {class_name}"
    );
}

#[wasm_bindgen_test]
async fn card_answer_display_text_fallback_is_centered() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <CardAnswerDisplay
                translations=Signal::derive(|| None::<Vec<String>>)
                description=Signal::derive(|| None::<String>)
                text=Signal::derive(|| "текст ответа".to_string())
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let class_name = wrapper
        .query_selector(".lesson-answer")
        .unwrap()
        .unwrap()
        .get_attribute("class")
        .unwrap_or_default();
    assert!(
        !class_name.contains("text-left"),
        "answer block must match the centered card layout; got classes: {class_name}"
    );
}

#[wasm_bindgen_test]
async fn card_answer_display_empty_renders_nothing() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <CardAnswerDisplay
                translations=Signal::derive(|| None::<Vec<String>>)
                description=Signal::derive(|| None::<String>)
                text=Signal::derive(String::new)
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let empty = wrapper.query_selector(".lesson-answer");
    assert!(
        empty.is_ok_and(|e| e.is_none()),
        "no translations and no text → no answer block"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// QuizOptions
// ═══════════════════════════════════════════════════════════════════════

fn quiz_options_fixture() -> Vec<origa::domain::QuizOption> {
    vec![
        origa::domain::QuizOption::new("たべる".to_string(), true, None),
        origa::domain::QuizOption::new("のむ".to_string(), false, None),
    ]
}

#[wasm_bindgen_test]
async fn quiz_options_click_selects_index() {
    let wrapper = create_wrapper();
    let (set_sel, get_sel) = shared_cell::<RwSignal<Option<usize>>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new(None);
        set_sel.set(Some(selected));
        view! {
            <QuizOptions
                options=quiz_options_fixture()
                selected_option=None
                on_select_option=Callback::new(move |i: usize| selected.set(Some(i)))
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    let selected = get_sel.get().expect("captured");
    tick().await;

    // Act: click the second option
    wrapper
        .query_selector("[data-testid=\"quiz-option-1\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(selected.get(), Some(1), "click must select index 1");
}

// uwuwu#2994: after the answer the grid gives way to the result body
// (`QuizWrongPicks` + the answer block) — covered by the task2994_*
// tests. The question side is the only state of this component.
// ═══════════════════════════════════════════════════════════════════════
// QuizOptionsMulti
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn quiz_options_multi_toggle_selects() {
    let wrapper = create_wrapper();
    let (set_sel, get_sel) = shared_cell::<RwSignal<HashSet<usize>>>();
    mount_with_i18n(&wrapper, move || {
        let selected = RwSignal::new(HashSet::new());
        set_sel.set(Some(selected));
        view! {
            <QuizOptionsMulti
                options=quiz_options_fixture()
                selected_options=HashSet::new()
                on_toggle=Callback::new(move |i: usize| {
                    selected.update(|s| {
                        if s.contains(&i) { s.remove(&i); } else { s.insert(i); }
                    });
                })
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    let selected = get_sel.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"quiz-option-0\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        selected.get(),
        HashSet::from([0usize]),
        "multi toggle must add the option to the selection"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Quiz action hierarchy (uwuwu#2252, audit uwuwu#2247): the skip action
// and equal answers must not wear the primary fill; the multi marker
// keeps the 8px grid gap from the option text; the submit label is mono.
// ═══════════════════════════════════════════════════════════════════════

fn computed_style_prop(element: &web_sys::Element, property: &str) -> String {
    web_sys::window()
        .expect("window in browser test")
        .get_computed_style(element)
        .expect("getComputedStyle resolves")
        .expect("element has a computed style")
        .get_property_value(property)
        .expect("property is a string")
}

fn multi_quiz_fixture() -> origa::domain::QuizCard {
    use origa::domain::{Card, Question, QuizCard, QuizMode, VocabularyCard};
    let vocab = VocabularyCard::new_with_pos(
        Question::new("cat".to_string()).unwrap(),
        None,
        Some(Question::new("ねこ".to_string()).unwrap()),
    );
    QuizCard::new(
        Card::Vocabulary(vocab),
        quiz_options_fixture(),
        QuizMode::Multi,
    )
}

#[wasm_bindgen_test]
async fn quiz_action_hierarchy_multi_submit_empty_is_neutral_body_dark_text() {
    use super::quiz_card::{QuizCardView, QuizVariant};

    inject_lesson_stylesheet();
    let wrapper = create_wrapper();
    let selected_options = RwSignal::new(HashSet::new());
    let selected_signal: Signal<HashSet<usize>> = selected_options.into();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=multi_quiz_fixture()
                show_result=Signal::from(false)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=selected_signal
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let submit = wrapper
        .query_selector("[data-testid=\"quiz-submit-btn\"]")
        .unwrap()
        .expect("multi submit button renders");

    // Empty pick = the skip action: neutral paper fill, NOT the primary
    // black fill (--fg-black, rgb(26, 25, 21)) the filled «Проверить»
    // state lawfully carries.
    let empty_bg = computed_style_prop(&submit, "background-color");
    assert_eq!(
        empty_bg, "rgb(253, 251, 247)",
        "empty multi submit must be neutral (--bg-paper), not the primary black fill; got {empty_bg}"
    );
    let empty_color = computed_style_prop(&submit, "color");
    assert_eq!(
        empty_color, "rgb(26, 25, 21)",
        "empty multi submit label must be dark text on the paper fill; got {empty_color}"
    );
    let empty_class = submit.class_name();
    assert!(
        empty_class.contains("quiz-option-neutral"),
        "empty multi submit reuses the neutral skip styling; got: {empty_class}"
    );
    assert!(
        !empty_class.contains("bg-[var(--fg-black)]"),
        "empty multi submit must not carry the primary fill class; got: {empty_class}"
    );
    // Body label in both states (uwuwu#2118: button labels are body text,
    // not the mono role; still no serif on «Не знаю» / «Проверить»).
    let font = computed_style_prop(&submit, "font-family");
    assert!(
        font.contains("Noto Sans") && !font.contains("Cormorant"),
        "submit label must be the Noto Sans body font, not serif; got: {font}"
    );

    // Non-empty pick = the lawful primary: black fill class, paper text.
    selected_options.set(HashSet::from([0usize]));
    tick().await;
    let filled_class = submit.class_name();
    assert!(
        filled_class.contains("bg-[var(--fg-black)]"),
        "non-empty multi submit keeps the primary fill; got: {filled_class}"
    );
    assert!(
        !filled_class.contains("quiz-option-neutral"),
        "non-empty multi submit must not stay neutral; got: {filled_class}"
    );
    let filled_color = computed_style_prop(&submit, "color");
    assert_eq!(
        filled_color, "rgb(253, 251, 247)",
        "filled submit label must be paper text on the black fill; got {filled_color}"
    );
    let filled_font = computed_style_prop(&submit, "font-family");
    assert!(
        filled_font.contains("Noto Sans") && !filled_font.contains("Cormorant"),
        "«Проверить» must be the Noto Sans body font, not serif; got: {filled_font}"
    );
}

#[wasm_bindgen_test]
async fn quiz_action_hierarchy_yesno_pair_shares_fill_and_border() {
    inject_lesson_stylesheet();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(false)
                selected_answer=None
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let no_button = wrapper
        .query_selector("[data-testid=\"yesno-no-btn\"]")
        .unwrap()
        .expect("НЕТ button renders");
    let yes_button = wrapper
        .query_selector("[data-testid=\"yesno-yes-btn\"]")
        .unwrap()
        .expect("ДА button renders");

    assert_eq!(
        computed_style_prop(&yes_button, "background-color"),
        computed_style_prop(&no_button, "background-color"),
        "НЕТ and ДА must share one fill (neither is the primary action)"
    );
    assert_eq!(
        computed_style_prop(&yes_button, "border-color"),
        computed_style_prop(&no_button, "border-color"),
        "НЕТ and ДА must share one border color (no double-frame asymmetry)"
    );
    // The shared fill is the neutral paper, not the olive primary
    // (--accent-olive, rgb(61, 69, 53)) the old ДА variant carried.
    assert_ne!(
        computed_style_prop(&yes_button, "background-color"),
        "rgb(61, 69, 53)",
        "ДА must not carry the olive primary fill"
    );
    assert_eq!(
        computed_style_prop(&yes_button, "background-color"),
        "rgb(253, 251, 247)",
        "the shared НЕТ/ДА fill must be the neutral paper (--bg-paper), \
         not a shared primary fill"
    );
}

#[wasm_bindgen_test]
async fn quiz_action_hierarchy_multi_marker_keeps_grid_gap_from_text() {
    inject_lesson_stylesheet();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <QuizOptionsMulti
                options=quiz_options_fixture()
                selected_options=HashSet::from([0usize])
                on_toggle=Callback::new(|_: usize| {})
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let option = wrapper
        .query_selector("[data-testid=\"quiz-option-0\"]")
        .unwrap()
        .expect("selected multi option renders");
    let marker = option
        .query_selector(".quiz-option-marker")
        .unwrap()
        .expect("the selection marker slot renders inside the option");
    let text = marker
        .next_element_sibling()
        .expect("the option text follows the marker in flow");
    // Grid step is 8px: the marker never touches the text.
    let gap = text.get_bounding_client_rect().left() - marker.get_bounding_client_rect().right();
    assert!(
        gap >= 7.5,
        "marker-to-text gap must be at least the 8px grid step; got {gap}"
    );
}

// Tester pin (uwuwu#2252): the marker slot is reserved for every option,
// selected or not, so toggling a pick never shifts the option text.
#[wasm_bindgen_test]
async fn quiz_action_hierarchy_marker_slot_reserved_when_unselected() {
    inject_lesson_stylesheet();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <QuizOptionsMulti
                options=quiz_options_fixture()
                selected_options=HashSet::from([0usize])
                on_toggle=Callback::new(|_: usize| {})
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let text_offset = |index: usize| {
        let option = wrapper
            .query_selector(&format!("[data-testid=\"quiz-option-{index}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("multi option {index} renders"));
        let marker = option
            .query_selector(".quiz-option-marker")
            .unwrap()
            .unwrap_or_else(|| panic!("option {index} keeps its marker slot"));
        // The harness injects raw input.css (@tailwind unprocessed), so
        // w-3/h-3 have no layout effect here: pin the width classes
        // directly, geometry alone cannot see the reserved slot width.
        let marker_class = marker.class_name();
        assert!(
            marker_class.contains("w-3") && marker_class.contains("h-3"),
            "option {index} marker slot must reserve the w-3/h-3 box; got: {marker_class}"
        );
        let marker_rect = marker.get_bounding_client_rect();
        let text = marker
            .next_element_sibling()
            .unwrap_or_else(|| panic!("option {index} text follows the marker slot"));
        text.get_bounding_client_rect().left() - marker_rect.left()
    };
    let selected_offset = text_offset(0);
    let unselected_offset = text_offset(1);
    assert!(
        (selected_offset - unselected_offset).abs() <= 1.0,
        "option text must sit at the same offset whether selected or not \
         (selected {selected_offset}, unselected {unselected_offset})"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// YesNoCardView (rendering with a reversed-vocab card)
// ═══════════════════════════════════════════════════════════════════════

fn yesno_fixture(is_correct: bool) -> origa::domain::YesNoCard {
    use origa::domain::{Card, Question, VocabularyCard, YesNoCard};
    let vocab = VocabularyCard::new_with_pos(
        Question::new("cat".to_string()).unwrap(),
        None,
        Some(Question::new("ねこ".to_string()).unwrap()),
    );
    let card = Card::Vocabulary(vocab);
    YesNoCard::new(
        card,
        "ねこ".to_string(),
        "ねこです。".to_string(),
        is_correct,
    )
}

/// The wasm harness mounts into bare HTML without the built stylesheet.
/// Inject the real one so computed margins match the shipped app.
fn inject_lesson_stylesheet() {
    crate::test_support::inject_app_stylesheet();
}

fn computed_margin_top(element: &web_sys::Element) -> String {
    web_sys::window()
        .expect("window in browser test")
        .get_computed_style(element)
        .expect("getComputedStyle resolves")
        .expect("element has a computed style")
        .get_property_value("margin-top")
        .expect("margin-top is a string")
}

#[wasm_bindgen_test]
async fn yesno_action_rows_share_one_gap_below_the_card() {
    // Arrange
    inject_lesson_stylesheet();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(false)
                selected_answer=None
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    // Act
    let no_button = wrapper
        .query_selector("[data-testid=\"yesno-no-btn\"]")
        .unwrap()
        .expect("НЕТ button renders");
    let no_row = no_button.parent_element().expect("row has a parent");
    let dont_know = wrapper
        .query_selector("[data-testid=\"yesno-dont-know-btn\"]")
        .unwrap()
        .expect("«Не знаю» button renders");
    let card = wrapper
        .query_selector("[data-testid=\"lesson-card-root\"]")
        .unwrap()
        .expect("lesson card renders");
    let no_margin = computed_margin_top(&no_row);
    let dont_know_margin = computed_margin_top(&dont_know);
    let gap = no_row.get_bounding_client_rect().top() - card.get_bounding_client_rect().bottom();

    // Assert
    assert_eq!(
        dont_know_margin, "16px",
        "the fallback row keeps its 16px gap"
    );
    assert_eq!(
        no_margin, dont_know_margin,
        "both action rows must share the same gap below the card"
    );
    // Контракт mt-4 (16 px), как у кнопки «Не знаю». Допуск ±0,5 px
    // покрывает субпиксельное округление границ, но не 12 или 20 px.
    assert!(
        (gap - 16.0).abs() < 0.5,
        "the gap below the card is 16px ±0.5, got {gap}"
    );
}

#[wasm_bindgen_test]
async fn yesno_card_view_shows_statement_and_buttons() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(false)
                selected_answer=None
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap();
    assert!(
        page.contains("ねこ"),
        "the word must render somewhere in the view; got: {page}"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"yesno-statement\"]")
            .unwrap()
            .is_some(),
        "the statement (claimed translation) must render on the question side"
    );
}

#[wasm_bindgen_test]
async fn yesno_card_view_correct_answer_still_shows_the_answer() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(true)
                selected_answer=Some(true)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let answer = wrapper.query_selector(".lesson-answer");
    assert!(
        answer.is_ok_and(|a| a.is_some()),
        "a correct answer must still reveal the card's answer, not just the Да/Нет verdict"
    );
}

// uwuwu#2994: a correct yes/no answer marks the claim ✓ in the body —
// no strip, no correct-answer line (the pick is trivially memorable).
// Locale note: `mount_with_i18n` provides the context without an
// explicit locale, so the default from build.rs (`Config::new("en")`)
// applies — assert against the en string
// (locales/en.json "ledger_row_correct_answer").
#[wasm_bindgen_test]
async fn yesno_card_view_correct_marks_the_claim_with_no_strip_or_answer_line() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(true)
                selected_answer=Some(true)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-result-body\"]")
            .unwrap()
            .is_some(),
        "the result body marker exists on a correct answer too; got: {page}"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"yesno-correct-answer\"]")
            .unwrap()
            .is_none(),
        "a correct answer must not name the right Да/Нет; got: {page}"
    );
    let mark = wrapper
        .query_selector("[data-testid=\"yesno-truth-mark\"]")
        .unwrap()
        .expect("the truth mark renders on the result");
    assert_eq!(mark.text_content().unwrap_or_default().trim(), "✓");
}

// uwuwu#2994: «не знаю» names the right Да/Нет in the card body; the
// strip is gone.
#[wasm_bindgen_test]
async fn yesno_card_view_dont_know_names_the_answer_in_the_body() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(true)
                selected_answer=None
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(true)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    let line = wrapper
        .query_selector("[data-testid=\"yesno-correct-answer\"]")
        .unwrap()
        .expect("a don't-know answer must name the right Да/Нет");
    assert!(
        line.text_content().unwrap_or_default().contains("Yes"),
        "the line names the right answer; got: {page}"
    );
}

// uwuwu#2251 (audit uwuwu#2247) supersedes the old hiding doctrine: a
// correct claim stays visible on the result — the learner must see what
// was asked even when they answered wrong on a true statement. The
// revealed answer below stays too; the ✓ mark carries the truth.
#[wasm_bindgen_test]
async fn yesno_card_view_correct_claim_stays_on_result() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(true)
                selected_answer=Some(true)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"yesno-statement\"]")
            .unwrap()
            .is_some(),
        "a correct claim must stay visible on the result (uwuwu#2247)"
    );
    let answer = wrapper.query_selector(".lesson-answer");
    assert!(
        answer.is_ok_and(|a| a.is_some()),
        "the card answer itself must stay revealed"
    );
}

// A distractor claim is NOT the answer — on the result side it stays as
// the contrast against the revealed truth (the negative scenario keeps
// its informative layout).
#[wasm_bindgen_test]
async fn yesno_card_view_distractor_claim_stays_on_result() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(false)
                show_result=Signal::from(true)
                selected_answer=Some(false)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"yesno-statement\"]")
            .unwrap()
            .is_some(),
        "a distractor claim must stay visible next to the revealed answer"
    );
}

fn yesno_kanji_fixture(is_correct: bool) -> origa::domain::YesNoCard {
    use origa::domain::YesNoCard;
    let kanji: origa::domain::Card = serde_json::from_str(r#"{"Kanji":{"kanji":{"text":"私"}}}"#)
        .expect("deserialize kanji card");
    YesNoCard::new(kanji, "私".to_string(), "я".to_string(), is_correct)
}

// The kanji yes/no result mounts the full KanjiCardDetails: readings and
// the «Значение» row are visible immediately — that row IS the card
// answer, so the plain answer block must NOT also render (the echo
// duplication is avoided by construction). The details expand stays.
#[wasm_bindgen_test]
async fn yesno_card_view_kanji_result_renders_full_card_details() {
    origa::dictionary::kanji::init_kanji(origa::dictionary::kanji::KanjiData {
        kanji_json: r#"{"kanji":[{"kanji":"私","jlpt":"N5","used_in":100,"description_ru":["я, личное местоимение"],"description_en":[],"radicals":["禾"],"popular_words":[],"on_readings":["シ"],"kun_readings":["わた"]}]}"#.to_string(),
    })
    .expect("mini kanji dict");

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_kanji_fixture(true)
                show_result=Signal::from(true)
                selected_answer=Some(true)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap_or_default();
    assert!(
        text.contains("シ"),
        "the kanji readings must render on the result; got: {text}"
    );
    assert!(
        text.contains("Meaning") && text.contains("я, личное местоимение"),
        "the «Значение» row must carry the kanji name; got: {text}"
    );
    assert!(
        wrapper.query_selector(".lesson-answer").unwrap().is_none(),
        "the plain answer block must not duplicate the details «Значение» row"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"kanji-details-toggle\"]")
            .unwrap()
            .is_some(),
        "the details expand toggle must be present"
    );
}

// The grammar yes/no result offers the rule expand (GrammarDetailsExpand
// carries its own toggle; the grammar dictionary is not loaded in the
// wasm env — the toggle still renders, degrading the body).
#[wasm_bindgen_test]
async fn yesno_card_view_grammar_result_offers_the_rule_expand() {
    use origa::domain::YesNoCard;
    let grammar: origa::domain::Card =
        serde_json::from_str(r#"{"Grammar":{"rule_id":"01ARZ3NDEKTSV4RRFFQ69G5FAV"}}"#)
            .expect("deserialize grammar card");
    let yesno = YesNoCard::new(
        grammar,
        "～てもいい".to_string(),
        "разрешение".to_string(),
        true,
    );

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <YesNoCardView
                yesno_card=yesno
                show_result=Signal::from(true)
                selected_answer=Some(true)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap_or_default();
    assert!(
        text.contains("More details"),
        "the grammar rule expand toggle must render on the result; got: {text}"
    );
}

// The non-kanji yes/no result keeps the compact answer block and the
// full-card expand must stay EMPTY: vocabulary/phrase cards have no
// separate full document, so any expand content would duplicate the
// answer rendered right above it.
#[wasm_bindgen_test]
async fn yesno_card_view_non_kanji_result_keeps_an_empty_expand() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(true)
                selected_answer=Some(true)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let expand = wrapper
        .query_selector("[data-testid=\"yesno-full-card-expand\"]")
        .ok()
        .flatten()
        .expect("the expand mount point must exist on the result");
    let expand_text = expand.text_content().unwrap_or_default();
    assert!(
        expand_text.trim().is_empty(),
        "a vocabulary yes/no result must not unfold a full card; got: {expand_text}"
    );
    assert!(
        !expand_text.contains("Meaning") && !expand_text.contains("シ"),
        "no kanji details may leak into a non-kanji result; got: {expand_text}"
    );
}

// The grammar quiz (QuizCardView) offers the rule expand only AFTER
// submission: before it the result gate keeps «More details» hidden —
// the rule breakdown must not leak while the learner is still answering.
#[wasm_bindgen_test]
async fn grammar_quiz_result_offers_the_rule_expand_only_after_submit() {
    use super::quiz_card::{QuizCardView, QuizVariant};
    use origa::domain::{QuizCard, QuizMode};

    let show_result = RwSignal::new(false);
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let grammar: origa::domain::Card =
            serde_json::from_str(r#"{"Grammar":{"rule_id":"01ARZ3NDEKTSV4RRFFQ69G5FAV"}}"#)
                .expect("deserialize grammar card");
        let quiz = QuizCard::new(
            grammar,
            vec![
                origa::domain::QuizOption::new("てもいい".to_string(), true, None),
                origa::domain::QuizOption::new("てもいわない".to_string(), false, None),
            ],
            QuizMode::Single,
        );
        view! {
            <QuizCardView
                quiz_card=quiz
                show_result=show_result.into()
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Grammar
                selected_options=Signal::derive(HashSet::new)
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let before = wrapper.text_content().unwrap();
    assert!(
        !before.contains("More details"),
        "the rule expand must stay hidden before submission; got: {before}"
    );

    show_result.set(true);
    tick().await;

    let after = wrapper.text_content().unwrap();
    assert!(
        after.contains("More details"),
        "the grammar quiz result must offer the rule expand; got: {after}"
    );
}

#[wasm_bindgen_test]
async fn yesno_card_view_incorrect_shows_correct_answer_line() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(true)
                selected_answer=Some(false)
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    // uwuwu#2994: the right Да/Нет is named in the card body, no strip.
    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    let line = wrapper
        .query_selector("[data-testid=\"yesno-correct-answer\"]")
        .unwrap()
        .expect("an incorrect answer must name the right Да/Нет in the body");
    assert!(
        line.text_content().unwrap_or_default().contains("Yes"),
        "an incorrect answer must reveal the correct Да/Нет; got: {page}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// LessonCompleteScreen (needs LessonContext + repository context)
// ═══════════════════════════════════════════════════════════════════════

fn lesson_context() -> crate::pages::lesson::LessonContext {
    use crate::pages::lesson::lesson_state::LessonState;
    crate::pages::lesson::LessonContext {
        repository: crate::repository::HybridUserRepository::new(),
        lesson_state: RwSignal::new(LessonState::default()),
        is_completed: RwSignal::new(true),
        reload_trigger: RwSignal::new(0),
        is_muted: RwSignal::new(false),
        known_kanji: RwSignal::new(HashSet::new()),
        native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
        // Static sample: tests that need a live AudioRecall card provide
        // their own context (see audio recall tests below).
        audio_mode_active: Memo::new(|_| false),
    }
}

/// Vocabulary card through its public serde representation —
/// `VocabularyCard::new` is `#[cfg(test)] pub(crate)` in the `origa` crate.
fn vocab_card_fixture(word: &str) -> origa::domain::Card {
    serde_json::from_str(&format!(
        r#"{{"Vocabulary":{{"word":{{"text":"{word}"}},"reverse_side":null,"pos":null}}}}"#
    ))
    .expect("deserialize vocab card fixture")
}

#[wasm_bindgen_test]
async fn lesson_complete_screen_renders_stats_and_finish_button() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, None, || {
        provide_context(lesson_context());
        provide_context(StoredValue::new(()));
        let is_completed = RwSignal::new(true);
        view! {
            <crate::pages::lesson::complete_screen::LessonCompleteScreen
                is_completed=is_completed
                review_count=12
            />
        }
        .into_any()
    });
    tick().await;

    let screen = wrapper
        .query_selector("[data-testid=\"lesson-complete-screen\"]")
        .ok()
        .flatten()
        .expect("complete screen must render with its context");
    assert!(
        screen
            .query_selector("[data-testid=\"lesson-complete-stats\"]")
            .unwrap()
            .is_some(),
        "stats block must render"
    );
    // Оговорки под «Пройдено» больше нет (uwuwu#2995): цифра считает
    // разные карты урока и ничего не поясняет текстом.
    assert!(
        screen
            .query_selector("[data-testid=\"lesson-complete-caption\"]")
            .unwrap()
            .is_none(),
        "the passed-count caption is removed"
    );
    assert!(
        screen.text_content().unwrap_or_default().contains("12"),
        "the passed count itself stays on the screen"
    );
}

/// `lesson_finish` fires programmatively at EACH exit-button click
/// entry (uwuwu#2594 D-class): on a fresh mount per button, the queue
/// read right after the synchronous click must contain exactly one
/// `lesson_finish`, and neither button carries a declarative attribute
/// any more. (A click navigates/flips completion state, so the two
/// buttons cannot share one mount.)
#[wasm_bindgen_test]
async fn lesson_complete_screen_buttons_queue_lesson_finish() {
    use crate::test_support::{pending_umami_event_names, reset_umami_globals};

    let window = web_sys::window().expect("window in browser test");

    for test_id in ["lesson-next-btn", "lesson-home-btn"] {
        reset_umami_globals(&window);
        let wrapper = create_wrapper();
        let _mount = mount_with_router_and_stores(&wrapper, None, || {
            provide_context(lesson_context());
            provide_context(StoredValue::new(()));
            let is_completed = RwSignal::new(true);
            view! {
                <crate::pages::lesson::complete_screen::LessonCompleteScreen
                    is_completed=is_completed
                    review_count=12
                />
            }
            .into_any()
        });
        tick().await;

        let button = wrapper
            .query_selector("[data-testid=\"lesson-complete-screen\"]")
            .unwrap()
            .unwrap()
            .query_selector(&format!("[data-testid=\"{test_id}\"]"))
            .unwrap()
            .unwrap()
            .unchecked_into::<web_sys::HtmlButtonElement>();
        assert!(
            button.get_attribute("data-umami-event").is_none(),
            "{test_id} must not carry a declarative data-umami-event (uwuwu#2594 D-class)"
        );

        button.click();

        assert_eq!(
            pending_umami_event_names(&window),
            ["lesson_finish"],
            "the {test_id} click must queue lesson_finish exactly once, synchronously"
        );
    }
    reset_umami_globals(&window);
}

/// `lesson_finish` carries the user event properties through the
/// production queue entry (uwuwu#3140): `locale`, `device` and
/// `platform` always, `jlpt` only for a signed-in user (the domain's
/// current level at mount). Both exit buttons, signed-in and anonymous.
/// Replacing the props with an empty list — the pre-#3140 behaviour —
/// reddens this pin.
#[wasm_bindgen_test]
async fn lesson_complete_screen_buttons_queue_lesson_finish_with_props() {
    use crate::test_support::{pending_umami_event_props, reset_umami_globals};

    let window = web_sys::window().expect("window in browser test");
    // `platform_name` must read this browser, not a Tauri stub a
    // neighbouring test installed on the shared page.
    let _ =
        js_sys::Reflect::delete_property(&window, &wasm_bindgen::JsValue::from_str("__TAURI__"));

    for signed_in in [true, false] {
        for test_id in ["lesson-next-btn", "lesson-home-btn"] {
            reset_umami_globals(&window);
            let wrapper = create_wrapper();
            let user = signed_in.then(|| test_user("lessonfinish3140"));
            let captured_i18n =
                StoredValue::new(None::<crate::i18n::I18nContext<crate::i18n::Locale>>);
            let _mount = mount_with_router_and_stores(&wrapper, user, move || {
                let i18n = crate::i18n::use_i18n();
                i18n.set_locale(crate::i18n::Locale::ru);
                captured_i18n.set_value(Some(i18n));
                provide_context(lesson_context());
                provide_context(StoredValue::new(()));
                let is_completed = RwSignal::new(true);
                view! {
                    <crate::pages::lesson::complete_screen::LessonCompleteScreen
                        is_completed=is_completed
                        review_count=12
                    />
                }
                .into_any()
            });
            tick().await;
            let settled_i18n = captured_i18n.get_value().expect("i18n captured at mount");
            let settled_locale = crate::test_support::settle_locale(&settled_i18n).await;

            let button = wrapper
                .query_selector("[data-testid=\"lesson-complete-screen\"]")
                .unwrap()
                .unwrap()
                .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                .unwrap()
                .unwrap()
                .unchecked_into::<web_sys::HtmlButtonElement>();
            button.click();

            let props: std::collections::BTreeMap<String, String> =
                pending_umami_event_props(&window, "lesson_finish")
                    .into_iter()
                    .collect();
            let keys: Vec<&str> = props.keys().map(String::as_str).collect();
            if signed_in {
                assert_eq!(
                    keys,
                    ["device", "jlpt", "locale", "platform"],
                    "{test_id} signed-in: lesson_finish property keys"
                );
                assert_eq!(props["jlpt"], "N5", "{test_id}: the domain's current level");
            } else {
                assert_eq!(
                    keys,
                    ["device", "locale", "platform"],
                    "{test_id} anonymous: no jlpt without a user"
                );
            }
            assert_eq!(
                props["locale"],
                crate::i18n::locale_code(&settled_locale),
                "{test_id}: the settled interface locale"
            );
            assert_eq!(props["device"], "desktop", "{test_id}: device class");
            assert_eq!(props["platform"], "web", "{test_id}: platform");
        }
    }
    reset_umami_globals(&window);
}

/// The «Пройдено N» stats card stays width-bounded and centered
/// (uwuwu#2564 phase 1) instead of stretching as a thin strip across
/// the whole screen.
#[wasm_bindgen_test]
async fn lesson_complete_stats_card_is_width_bounded() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, None, || {
        provide_context(lesson_context());
        provide_context(StoredValue::new(()));
        let is_completed = RwSignal::new(true);
        view! {
            <crate::pages::lesson::complete_screen::LessonCompleteScreen
                is_completed=is_completed
                review_count=5
            />
        }
        .into_any()
    });
    tick().await;

    let stats = wrapper
        .query_selector("[data-testid=\"lesson-complete-stats\"]")
        .unwrap()
        .expect("stats block must render");
    let card_class = stats
        .parent_element()
        .and_then(|el| el.get_attribute("class"))
        .unwrap_or_default();
    assert!(
        card_class.contains("max-w-xl")
            && card_class.contains("w-full")
            && card_class.contains("mx-auto"),
        "the complete stats card must be width-bounded and centered \
         (max-w-xl + w-full + mx-auto); got class: {card_class}"
    );
}

/// Both empty-lesson diagnosis blocks share the left axis with their
/// texts (uwuwu#2564 phase 1): no centered CTA under left-aligned
/// copy. One render with both flags pins both blocks — the phase-1
/// delta flipped deck and limit blocks alike.
#[wasm_bindgen_test]
async fn lesson_empty_blocks_align_left() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, None, || {
        let diagnosis = RwSignal::new(Some(origa::domain::LessonEmptyDiagnosis {
            deck_exhausted: true,
            daily_limit_reached: true,
            next_review: None,
        }));
        view! {
            <super::empty_state_view::LessonEmptyState diagnosis=diagnosis />
        }
        .into_any()
    });
    tick().await;

    for test_id in ["lesson-empty-deck-block", "lesson-empty-limit-block"] {
        let block = wrapper
            .query_selector(&format!("[data-testid=\"{test_id}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("{test_id} must render for this diagnosis"));
        let class = block.get_attribute("class").unwrap_or_default();
        assert!(
            class.contains("items-start") && !class.contains("items-center"),
            "{test_id} must align on the left axis; got class: {class}"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// PhraseCardView
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn phrase_card_view_renders_options_and_quiz_tags() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <PhraseCardView
                card_type=super::card_type::CardType::Phrase
                audio_file="test.opus".to_string()
                options=quiz_options_fixture()
                show_result=Signal::from(false)
                selected_option=None
                on_select_option=Callback::new(|_: usize| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=false
                phrase_text=Some("これはペンです".to_string())
                known_kanji=Signal::derive(HashSet::new)
                waiting_for_next=Signal::from(false)
                on_next_card=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    let root = wrapper
        .query_selector("[data-testid=\"lesson-card-root\"]")
        .ok()
        .flatten()
        .expect("phrase card root must render");
    assert!(!root.text_content().unwrap().is_empty());
    // Two quiz options + the don't-know button render before answering
    for index in 0..2 {
        assert!(
            wrapper
                .query_selector(&format!("[data-testid=\"quiz-option-{index}\"]"))
                .unwrap()
                .is_some(),
            "option {index} must render"
        );
    }
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-dont-know-btn\"]")
            .unwrap()
            .is_some(),
        "don't-know button must render before answering"
    );
}

#[wasm_bindgen_test]
async fn phrase_card_view_result_shows_next_button() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <PhraseCardView
                card_type=super::card_type::CardType::Phrase
                audio_file="test.opus".to_string()
                options=quiz_options_fixture()
                show_result=Signal::from(true)
                selected_option=Some(0)
                on_select_option=Callback::new(|_: usize| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=false
                phrase_text=Some("これはペンです".to_string())
                known_kanji=Signal::derive(HashSet::new)
                waiting_for_next=Signal::from(true)
                on_next_card=Callback::new(|()| {})
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"lesson-card-next-btn\"]")
            .unwrap()
            .is_some(),
        "waiting_for_next must show the next-card button"
    );

    // The phrase text itself renders only after the result is shown
    let page = wrapper.text_content().unwrap();
    assert!(
        page.contains("これはペンです"),
        "the phrase must render with the result; got: {page}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// BinaryRatingButtons — phrase self-assessment configuration
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn phrase_rating_row_clicks_dispatch_ratings() {
    let wrapper = create_wrapper();
    let (set_rating, get_rating) = shared_cell::<RwSignal<Option<origa::domain::Rating>>>();
    mount_with_i18n(&wrapper, move || {
        let rating = RwSignal::new(None);
        set_rating.set(Some(rating));
        let on_rate = Callback::new(move |r: origa::domain::Rating| rating.set(Some(r)));
        view! {
            <BinaryRatingButtons
                left_label="не понял".to_string()
                right_label="понял".to_string()
                left_test_id="prb1-did-not-understand"
                right_test_id="prb1-understood"
                left_hint="[1]"
                right_hint="[2]"
                on_left=Callback::new(move |_| on_rate.run(origa::domain::Rating::Again))
                on_right=Callback::new(move |_| on_rate.run(origa::domain::Rating::Good))
            />
        }
        .into_any()
    });
    let rating = get_rating.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"prb1-did-not-understand\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;
    assert_eq!(rating.get(), Some(origa::domain::Rating::Again));

    wrapper
        .query_selector("[data-testid=\"prb1-understood\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;
    assert_eq!(rating.get(), Some(origa::domain::Rating::Good));
}

#[wasm_bindgen_test]
async fn phrase_rating_row_disabled_blocks_dispatch() {
    let wrapper = create_wrapper();
    let (set_rating, get_rating) = shared_cell::<RwSignal<Option<origa::domain::Rating>>>();
    mount_with_i18n(&wrapper, move || {
        let rating = RwSignal::new(None);
        set_rating.set(Some(rating));
        let on_rate = Callback::new(move |r: origa::domain::Rating| rating.set(Some(r)));
        view! {
            <BinaryRatingButtons
                left_label="не понял".to_string()
                right_label="понял".to_string()
                left_test_id="prb2-did-not-understand"
                right_test_id="prb2-understood"
                left_hint="[1]"
                right_hint="[2]"
                disabled=Signal::from(true)
                on_left=Callback::new(move |_| on_rate.run(origa::domain::Rating::Again))
                on_right=Callback::new(move |_| on_rate.run(origa::domain::Rating::Good))
            />
        }
        .into_any()
    });
    let rating = get_rating.get().expect("captured");
    tick().await;

    let understood = wrapper
        .query_selector("[data-testid=\"prb2-understood\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(understood.disabled());
    understood.click();
    tick().await;

    assert!(rating.get().is_none(), "disabled button must not dispatch");
}

// ═══════════════════════════════════════════════════════════════════════
// uwuwu#2994: multi-quiz result body (the struck picks replace the strip)
// ═══════════════════════════════════════════════════════════════════════

/// A kanji reading quiz: options 0 (ОН) and 1 (КУН) are correct, 2 is a
/// distractor without a tag.
fn tagged_multi_fixture() -> origa::domain::QuizCard {
    use origa::domain::{Card, QuizCard, QuizMode};
    let kanji: Card = serde_json::from_str(r#"{"Kanji":{"kanji":{"text":"食"}}}"#)
        .expect("deserialize kanji card");
    QuizCard::new(
        kanji,
        vec![
            origa::domain::QuizOption::new("ショク".to_string(), true, Some("ON".to_string())),
            origa::domain::QuizOption::new("た".to_string(), true, Some("KUN".to_string())),
            origa::domain::QuizOption::new("のむ".to_string(), false, None),
        ],
        QuizMode::Multi,
    )
}

// A wrong extra pick is struck as plain text above the answer block;
// picked-correct and missed readings are not listed (the answer block
// carries every reading). uwuwu#2265: in RU the ON/KUN tags render as
// the localized reading terms («онъёми»/«кунъёми»), never the Latin
// machine tags.
#[wasm_bindgen_test]
async fn task2994_multi_partial_shows_the_struck_extra_pick_only() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let i18n = crate::i18n::use_i18n();
        i18n.set_locale(crate::i18n::Locale::ru);
        view! {
            <QuizCardView
                quiz_card=tagged_multi_fixture()
                show_result=Signal::from(true)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from([0usize, 2].into_iter().collect::<HashSet<usize>>())
                multi_submitted=Signal::from(true)
                multi_result=Some(origa::domain::MultiQuizResult {
            correct_selections: vec![0],
            missed: vec![1],
            wrong_selections: vec![2],
            is_perfect: false,
        })
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert_no_option_tiles(&wrapper, &page);
    let body = result_body(&wrapper, &page);
    assert_eq!(body.get_attribute("data-quiz-struck").as_deref(), Some("1"));
    assert_eq!(body.get_attribute("data-quiz-missed").as_deref(), Some("1"));
    assert!(
        wrong_pick(&wrapper, 2).is_some(),
        "the extra pick is struck; got: {page}"
    );
    assert!(
        wrong_pick(&wrapper, 0).is_none(),
        "a correct pick is never struck"
    );
    assert!(
        wrong_pick(&wrapper, 1).is_none(),
        "a missed answer is never struck"
    );
    assert!(
        !page.contains("ON") && !page.contains("KUN"),
        "Latin machine tags must not leak into the RU UI; got: {page}"
    );
}

// uwuwu#2994: «не знаю» on a multi quiz shows the answer block alone.
#[wasm_bindgen_test]
async fn task2994_multi_dont_know_shows_the_answer_block_unstruck() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=tagged_multi_fixture()
                show_result=Signal::from(true)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(true)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from([].into_iter().collect::<HashSet<usize>>())
                multi_submitted=Signal::from(true)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert_no_option_tiles(&wrapper, &page);
    let body = result_body(&wrapper, &page);
    assert_eq!(body.get_attribute("data-quiz-struck").as_deref(), Some("0"));
    for index in 0..3 {
        assert!(
            wrong_pick(&wrapper, index).is_none(),
            "nothing is struck on «не знаю»; pick {index}"
        );
    }
}

// uwuwu#2994: the multi question side keeps toggle buttons and carries
// no result marker.
#[wasm_bindgen_test]
async fn task2994_multi_question_side_keeps_toggle_buttons() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=tagged_multi_fixture()
                show_result=Signal::from(false)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from([1].into_iter().collect::<HashSet<usize>>())
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-result-body\"]")
            .unwrap()
            .is_none()
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-option-0\"]")
            .unwrap()
            .is_some()
    );
}

// Lenient pass (#822): one reading missed, nothing wrong — the answer
// block alone, and the body counts one missed so the scenario can
// recognise the state.
#[wasm_bindgen_test]
async fn task2994_multi_lenient_pass_counts_the_missed_reading() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <QuizCardView
                quiz_card=tagged_multi_fixture()
                show_result=Signal::from(true)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::from([0usize].into_iter().collect::<HashSet<usize>>())
                multi_submitted=Signal::from(true)
                multi_result=Some(origa::domain::MultiQuizResult {
            correct_selections: vec![0],
            missed: vec![1],
            wrong_selections: vec![2],
            is_perfect: false,
        })
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap_or_default();
    assert_no_feedback_strip(&wrapper, &page);
    let body = result_body(&wrapper, &page);
    assert_eq!(body.get_attribute("data-quiz-struck").as_deref(), Some("0"));
    assert_eq!(body.get_attribute("data-quiz-missed").as_deref(), Some("1"));
    for index in 0..3 {
        assert!(wrong_pick(&wrapper, index).is_none());
    }
}

// ═══════════════════════════════════════════════════════════════════════
// QuizFullCardExpand on the quiz result (kanji name contract, ex-#822)
// ═══════════════════════════════════════════════════════════════════════

/// The #822 name-box guard transfers to the full-card expand: an
/// unresolvable kanji name (`card.answer` fails) renders NOTHING —
/// no empty «Значение» row after submit. The kanji here is absent from
/// every mini dictionary the suite initializes, so the degraded branch
/// holds no matter which test initialized the shared dictionary first
/// (wasm-bindgen-test runs in source order, the OnceLock is suite-wide).
#[wasm_bindgen_test]
async fn kanji_reading_quiz_unresolvable_name_hides_empty_name_box() {
    use super::quiz_card::{QuizCardView, QuizVariant};
    use origa::domain::{QuizCard, QuizMode};

    let wrapper = create_wrapper();
    let (set_label, get_label) = shared_cell::<String>();
    mount_with_i18n(&wrapper, move || {
        let i18n = crate::i18n::use_i18n();
        set_label.set(Some(
            crate::i18n::td_string!(i18n.get_locale_untracked(), lesson.meaning).to_string(),
        ));
        let kanji: origa::domain::Card =
            serde_json::from_str(r#"{"Kanji":{"kanji":{"text":"漢"}}}"#)
                .expect("deserialize kanji card");
        let quiz = QuizCard::new(
            kanji,
            vec![
                origa::domain::QuizOption::new("シ".to_string(), true, None),
                origa::domain::QuizOption::new("ソチ".to_string(), false, None),
            ],
            QuizMode::Multi,
        );
        view! {
            <QuizCardView
                quiz_card=quiz
                show_result=Signal::from(true)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::derive(HashSet::new)
                multi_submitted=Signal::from(true)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap();
    assert!(
        !text.contains(get_label.take().expect("captured").as_str()),
        "empty kanji name must hide the name content; got: {text}"
    );
}

/// The multi reading-quiz result keeps the #822 intent — the kanji name
/// is visible on the answer side — now carried by the full-card expand's
/// «Значение» row (the dedicated name box is superseded). With a mini
/// dictionary the expand renders readings + meaning.
#[wasm_bindgen_test]
async fn kanji_reading_quiz_result_shows_meaning_via_full_card_expand() {
    use super::quiz_card::{QuizCardView, QuizVariant};
    use origa::domain::{QuizCard, QuizMode};

    origa::dictionary::kanji::init_kanji(origa::dictionary::kanji::KanjiData {
        kanji_json: r#"{"kanji":[{"kanji":"私","jlpt":"N5","used_in":100,"description_ru":["я, личное местоимение"],"description_en":[],"radicals":["禾"],"popular_words":[],"on_readings":["シ"],"kun_readings":["わた"]}]}"#.to_string(),
    })
    .expect("mini kanji dict");

    let wrapper = create_wrapper();
    let (set_label, get_label) = shared_cell::<String>();
    mount_with_i18n(&wrapper, move || {
        let i18n = crate::i18n::use_i18n();
        set_label.set(Some(
            crate::i18n::td_string!(i18n.get_locale_untracked(), lesson.meaning).to_string(),
        ));
        let kanji: origa::domain::Card =
            serde_json::from_str(r#"{"Kanji":{"kanji":{"text":"私"}}}"#)
                .expect("deserialize kanji card");
        let quiz = QuizCard::new(
            kanji,
            vec![
                origa::domain::QuizOption::new("シ".to_string(), true, None),
                origa::domain::QuizOption::new("ソチ".to_string(), false, None),
            ],
            QuizMode::Multi,
        );
        view! {
            <QuizCardView
                quiz_card=quiz
                show_result=Signal::from(true)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::derive(HashSet::new)
                multi_submitted=Signal::from(true)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap();
    assert!(
        text.contains(get_label.take().expect("captured").as_str()),
        "the «Значение» label must render on the multi quiz result; got: {text}"
    );
    assert!(
        text.contains("я, личное местоимение"),
        "the kanji name must render via the details block; got: {text}"
    );
    assert!(
        text.contains("シ"),
        "the readings must render above the meaning; got: {text}"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"kanji-details-toggle\"]")
            .unwrap()
            .is_some(),
        "the details expand toggle must be present"
    );
}

/// Owner request (reading-quiz answer side): the writing ANIMATION under
/// the big glyph ate the answer space — it is removed entirely (both
/// sides: the block lived outside the show_result gate, and «просто
/// удали» settles the scope). The big glyph itself stays. Guards the
/// removal against a merge resurrecting `KanjiWritingSection`.
#[wasm_bindgen_test]
async fn kanji_reading_quiz_renders_no_writing_animation() {
    use super::quiz_card::{QuizCardView, QuizVariant};
    use origa::domain::{QuizCard, QuizMode};

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let kanji: origa::domain::Card =
            serde_json::from_str(r#"{"Kanji":{"kanji":{"text":"私"}}}"#)
                .expect("deserialize kanji card");
        let quiz = QuizCard::new(
            kanji,
            vec![
                origa::domain::QuizOption::new("シ".to_string(), true, None),
                origa::domain::QuizOption::new("ソチ".to_string(), false, None),
            ],
            QuizMode::Multi,
        );
        view! {
            <QuizCardView
                quiz_card=quiz
                show_result=Signal::from(true)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::derive(HashSet::new)
                multi_submitted=Signal::from(true)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    // The question glyph survives…
    assert!(
        wrapper
            .query_selector("[data-testid=\"lesson-quiz-kanji\"]")
            .unwrap()
            .is_some(),
        "the big kanji glyph stays on the reading quiz"
    );
    // …while the animation section and the animation canvas are gone.
    assert!(
        wrapper
            .query_selector(".kanji-writing-section")
            .unwrap()
            .is_none(),
        "the writing-animation section must not render on the reading quiz"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"kanji-animation\"]")
            .unwrap()
            .is_none(),
        "the kanji animation element must not render on the reading quiz"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Acquaintance training (режим знакомства — часть основного потока)
// ═══════════════════════════════════════════════════════════════════════

mod acquaintance_training {
    use super::*;
    use crate::pages::lesson::acquaintance_state::{
        AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, AcquaintanceState,
    };
    use crate::pages::lesson::acquaintance_view::AcquaintanceHeaderStrip;
    use crate::pages::lesson::acquaintance_view::AcquaintanceView;
    use crate::pages::lesson::training_view::TrainingBody;
    use ulid::Ulid;

    fn acq_context(stage: AcquaintanceStage) -> AcquaintanceContext {
        let state = RwSignal::new(AcquaintanceState::default());
        // stage выставляется отдельно через update (Default = Inactive).
        state.update(|s| s.stage = stage);
        AcquaintanceContext {
            repository: crate::repository::HybridUserRepository::new(),
            state,
            slides: RwSignal::new(Vec::new()),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            current_card: RwSignal::new(None),
            showing_answer: RwSignal::new(false),
            audio_front: RwSignal::new(false),
            acquaintance_randomizer: test_acquaintance_randomizer(),
            coin_randomizer: test_coin_randomizer(),
        }
    }

    /// Монетные броски не двигают витковый порядок: монета рисует из
    /// монетного потока контекста, витки — из потока знакомства.
    /// Пин идёт через производственные методы контекста (не два
    /// независимых RNG): связка монеты с потоком витков красит его.
    #[wasm_bindgen_test]
    fn coin_rolls_do_not_move_the_rotation_order() {
        // Arrange: два тождественных контекста и один пул карт
        let cards: Vec<Ulid> = (0..7).map(|_| Ulid::new()).collect();
        let plain = acq_context(AcquaintanceStage::Training);
        let coin_ctx = acq_context(AcquaintanceStage::Training);

        // Act: второй контекст бросает монету перед витковым порядком
        let rolls: Vec<bool> = (0..16).map(|_| coin_ctx.next_coin_roll()).collect();
        let plain_order = plain.with_acquaintance_randomizer(|rng| {
            crate::pages::lesson::training_view::shuffled_order(cards.clone(), rng)
        });
        let coin_order = coin_ctx.with_acquaintance_randomizer(|rng| {
            crate::pages::lesson::training_view::shuffled_order(cards, rng)
        });

        // Assert: фикстура невакуумна (монета даёт оба исхода),
        // порядок витков от бросков не зависит
        assert!(
            rolls.iter().any(|roll| *roll) && rolls.iter().any(|roll| !*roll),
            "фикстура: монета должна дать оба исхода: {rolls:?}"
        );
        assert_eq!(plain_order, coin_order);
    }

    /// Внедряет настоящую таблицу стилей приложения в страницу теста:
    /// wasm-тесты бегут в bare-HTML без dist-CSS, а computed-стили
    /// (`.front-dimmed` + `:has(.kanji-popup)`) браузер считает только по
    /// загруженному CSS. `@tailwind`-директивы браузер пропускает как
    /// неизвестные at-правила — остальной CSS применяется.
    fn inject_app_stylesheet() {
        let doc = document();
        let head = doc.head().expect("test page has a <head>");
        if head
            .query_selector("style[data-app-css]")
            .expect("querySelector on <head>")
            .is_some()
        {
            return;
        }
        let style = doc.create_element("style").expect("<style> creates");
        style.set_attribute("data-app-css", "").expect("attr sets");
        style.set_text_content(Some(include_str!("../../../input.css")));
        head.append_child(&style).expect("<style> appends");
    }

    fn computed_opacity(el: &web_sys::Element) -> String {
        web_sys::window()
            .expect("window in browser test")
            .get_computed_style(el)
            .expect("getComputedStyle resolves")
            .expect("element has a computed style")
            .get_property_value("opacity")
            .expect("opacity is a string")
    }
    /// Тултип кандзи на приглушённом вопросе (сторона ответа) обязан быть
    /// непрозрачным: opacity обёртки снимается, пока тултип открыт
    /// (`.front-dimmed:has(.kanji-popup)`). Регресс — возврат к голому
    /// `opacity-60` на обёртке: тогда каскад приглушал и тултип.
    #[wasm_bindgen_test]
    async fn answered_front_dim_lifts_while_kanji_tooltip_open() {
        // Arrange: настоящий CSS + мини-кандзи-словарь для тултипа
        inject_app_stylesheet();
        origa::dictionary::kanji::init_kanji(origa::dictionary::kanji::KanjiData {
            kanji_json: r#"{"kanji":[{"kanji":"私","jlpt":"N5","used_in":100,"description_ru":["я, личное местоимение"],"description_en":[],"radicals":["禾"],"popular_words":[],"on_readings":["シ"],"kun_readings":["わた"]}]}"#.to_string(),
        })
        .expect("mini kanji dict");

        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Vocabulary,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "私".to_string(),
            pos_label: None,
            translations: vec!["я".to_string()],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <TrainingBody ctx=c2.clone() /> }.into_any()
        });
        tick().await;

        // Act: раскрыть ответ — фронт приглушён.
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        let front_wrap = wrapper
            .query_selector(".front-dimmed")
            .expect("querySelector works")
            .expect("после раскрытия фронт приглушён классом front-dimmed");
        assert_eq!(
            computed_opacity(&front_wrap),
            "0.6",
            "вопрос на стороне ответа приглушён"
        );

        // Открыть тултип кандзи кликом — приглушение снимается.
        wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"] .kanji-char-hover")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        assert!(
            wrapper.query_selector(".kanji-popup").unwrap().is_some(),
            "клик по кандзи открывает тултип"
        );
        assert_eq!(
            computed_opacity(&front_wrap),
            "1",
            "открытый тултип снимает приглушение обёртки — сам тултип непрозрачен"
        );

        // Закрыть тултип повторным кликом — приглушение возвращается.
        wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"] .kanji-char-hover")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        assert!(
            wrapper.query_selector(".kanji-popup").unwrap().is_none(),
            "повторный клик закрывает тултип"
        );
        assert_eq!(
            computed_opacity(&front_wrap),
            "0.6",
            "закрытый тултип возвращает приглушение вопроса"
        );
    }

    /// Финальный ответ тренировки (HandCompleted) замораживает отвеченную
    /// карту до монтирования экрана завершения: ответ остаётся на экране
    /// (без «лишнего вопроса»), кнопки рейтинга/раскрытия скрыты — окно
    /// финиша закрывается только экраном «Знакомство завершено».
    /// Одновременно guards от remount-регрессий: обновление состояния
    /// финиша не должно перемонтировать дерево тренировки.
    #[wasm_bindgen_test]
    async fn final_answer_freezes_answered_card_until_completion_screen() {
        use crate::test_support::{install_session_for_user, test_user};
        use origa::traits::UserRepository;

        // The hand-completion persistence (CompleteAcquaintanceHandUseCase)
        // resolves the current user: seed the user the session resolves to.
        // Without it the use case fails on an empty store, and the
        // fail-fast resolution (session cache, no IndexedDB round-trip)
        // races the freeze assert below — the completion screen would
        // replace the frozen card before the assert reads it. With the
        // seeded user the save runs real IndexedDB macrotasks, the exact
        // persistence window this test freezes against.
        let repository = crate::repository::HybridUserRepository::new();
        let seeded_user = test_user("acq-final");
        repository.save(&seeded_user).await.expect("user seeded");
        let _session = install_session_for_user(&seeded_user);

        // Arrange: рука из одного кандзи (критерий — 3 «помню»)
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Kanji,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: None,
            kun_readings: None,
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Act: три «помню» — третья закрывает руку (HandCompleted).
        for _ in 0..3 {
            wrapper
                .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
            wrapper
                .query_selector("[data-testid=\"acquaintance-rating-remember\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
        }

        // Assert: окно финиша — отвеченная карта заморожена, лишнего
        // вопроса нет, кнопки скрыты.
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-answer\"]")
                .unwrap()
                .is_some(),
            "финальный ответ остаётся на экране — «лишнего вопроса» нет"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-rating-remember\"]")
                .unwrap()
                .is_none(),
            "кнопки рейтинга скрыты в окне финиша"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
                .unwrap()
                .is_none(),
            "кнопка раскрытия скрыта в окне финиша"
        );

        // Персистенция (IDB-макротаск) завершает руку — экран завершения
        // сменяет замороженную карту (фикс #462: сейв до Completed).
        let mut persisted = false;
        for _ in 0..100 {
            if ctx.state.get_untracked().stage == AcquaintanceStage::Completed {
                persisted = true;
                break;
            }
            tick().await;
            gloo_timers::future::TimeoutFuture::new(10).await;
        }
        assert!(
            persisted,
            "persistence poll exhausted (~1s): stage never reached Completed"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-completed\"]")
                .unwrap()
                .is_some(),
            "экран «Знакомство завершено» сменил замороженную карту"
        );
    }

    /// Reload урока переиспользует тот же AcquaintanceState (content.rs):
    /// после Completed окно финиша обязано сниматься — вторая рука сессии
    /// работает (кнопки показа на месте). Регресс — несброшенный
    /// hand_finishing ослеплял новую руку (ревью PR #498).
    #[wasm_bindgen_test]
    async fn state_reuse_after_completion_recovers_buttons_for_next_hand() {
        // Arrange: рука №1 — кандзи, критерий 3 «помню»
        let ctx = acq_context(AcquaintanceStage::Training);
        let first_card = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    first_card,
                    origa::domain::CardType::Kanji,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id: first_card,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: None,
            kun_readings: None,
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        for _ in 0..3 {
            wrapper
                .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
            wrapper
                .query_selector("[data-testid=\"acquaintance-rating-remember\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
        }
        let mut persisted = false;
        for _ in 0..100 {
            if ctx.state.get_untracked().stage == AcquaintanceStage::Completed {
                persisted = true;
                break;
            }
            tick().await;
            gloo_timers::future::TimeoutFuture::new(10).await;
        }
        assert!(persisted, "рука №1 закрылась");
        assert!(
            ctx.state.get_untracked().hand_finishing,
            "после закрытия руки №1 окно финиша активно"
        );

        // Act: reload урока — новая рука пишется в тот же state тем же
        // путём, что и content.rs (start_new_hand).
        let second_card = Ulid::new();
        let second_hand = origa::domain::AcquaintanceHand::new(vec![(
            second_card,
            origa::domain::CardType::Vocabulary,
        )])
        .unwrap();
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id: second_card,
            word: "私".to_string(),
            pos_label: None,
            translations: vec!["я".to_string()],
        }]);
        ctx.state.update(|state| state.start_new_hand(second_hand));
        tick().await;

        // Assert: префаза руки №2 жива — бар и кнопки показа на месте.
        assert_eq!(
            ctx.state.get_untracked().stage,
            AcquaintanceStage::Presentation,
            "рука №2 начинается с показа"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-action-bar\"]")
                .unwrap()
                .is_some(),
            "бар действий руки №2 смонтирован (пустой полосы нет)"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-next-btn\"]")
                .unwrap()
                .is_some(),
            "«Дальше» руки №2 доступна — окно финиша снято"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-know-btn\"]")
                .unwrap()
                .is_some(),
            "«Уже знаю» руки №2 доступна"
        );
    }

    #[wasm_bindgen_test]
    async fn training_answer_keeps_the_question_visible() {
        // Arrange: тренировка одного слова
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Vocabulary,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "私".to_string(),
            pos_label: None,
            translations: vec!["я".to_string()],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <TrainingBody ctx=c2.clone() /> }.into_any()
        });
        tick().await;

        // До раскрытия: фронт есть, ответа нет.
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-front\"]")
                .unwrap()
                .is_some()
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-answer\"]")
                .unwrap()
                .is_none()
        );

        // Act: раскрыть ответ
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: вопрос остаётся видимым сверху, ответ — под ним
        // (паттерн обычного урока: вопрос уменьшенный, divider, ответ).
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-front\"]")
                .unwrap()
                .is_some(),
            "фронт остаётся на стороне ответа"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-answer\"]")
                .unwrap()
                .is_some()
        );
    }

    /// Пара фронт/ответ грамматики (uwuwu#2259 срез 2): обе стороны
    /// рендерят JP-строку из одного токенного источника, поэтому чтения
    /// на обеих сторонах совпадают; перевод присутствует отдельным
    /// абзацем; JP-строка ответа — без emphasis-маркеров (названная
    /// потеря ветки запинена здесь, а не молча).
    #[wasm_bindgen_test]
    async fn training_grammar_front_and_answer_share_token_readings() {
        use origa::domain::{
            PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
            reset_precomputed_store,
        };

        // Arrange: грамматическая карта, JP-пример с emphasis-маркерами.
        // Precomputed-запись с намеренно конфликтующими источниками
        // (спаны несут леммное чтение, токены — контекстное): обе стороны
        // обязаны рендерить токены, иначе пары разойдутся.
        install_precomputed_entry(
            "彼は学生です。",
            PrecomputedEntry {
                furigana_spans: vec![origa::domain::AnnotatedSpan {
                    text: "彼".to_string(),
                    reading: Some("かれ".to_string()),
                    reading_spans: vec![origa::dictionary::furigana_dict::ReadingSpan {
                        start_index: 0,
                        end_index: 0,
                        text: "かれ".to_string(),
                    }],
                }],
                tokens: vec![
                    PrecomputedToken {
                        surface: "彼".to_string(),
                        base: "彼".to_string(),
                        reading: "カレ".to_string(),
                        pos: PartOfSpeech::Pronoun,
                    },
                    PrecomputedToken {
                        surface: "は".to_string(),
                        base: "は".to_string(),
                        reading: "ハ".to_string(),
                        pos: PartOfSpeech::Particle,
                    },
                    PrecomputedToken {
                        surface: "学生".to_string(),
                        base: "学生".to_string(),
                        reading: "ガクセイ".to_string(),
                        pos: PartOfSpeech::Noun,
                    },
                    PrecomputedToken {
                        surface: "です".to_string(),
                        base: "です".to_string(),
                        reading: "デス".to_string(),
                        pos: PartOfSpeech::AuxiliaryVerb,
                    },
                    PrecomputedToken {
                        surface: "。".to_string(),
                        base: "。".to_string(),
                        reading: "。".to_string(),
                        pos: PartOfSpeech::Symbol,
                    },
                ],
            },
        );
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Grammar,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "Утверждение".to_string(),
            how_to_form: String::new(),
            examples: "```\n彼は**学生**です。\nHe is a student.\n```".to_string(),
            explanation: String::new(),
            common_mistakes: vec![],
            notes: vec![],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <TrainingBody ctx=c2.clone() /> }.into_any()
        });
        tick().await;

        // Пары (базовый текст сегмента, чтение) по ruby-элементам —
        // привязка чтение↔токен, а не склеенная строка чтений: joined-текст
        // пропустил бы регрессию «одно чтение на весь сегмент» (Low-2
        // ревью результата uwuwu#2259). Текст ruby = база + "(" + чтение
        // + ")" из rp/rt.
        fn ruby_pairs(root: &web_sys::Element) -> Vec<(String, String)> {
            let nodes = root.query_selector_all("ruby").expect("ruby query");
            let mut out = Vec::new();
            for index in 0..nodes.length() {
                let Some(node) = nodes.get(index) else {
                    continue;
                };
                let Some(el) = node.dyn_ref::<web_sys::Element>() else {
                    continue;
                };
                let Ok(Some(rt)) = el.query_selector("rt") else {
                    continue;
                };
                let reading = rt.text_content().unwrap_or_default();
                let full = el.text_content().unwrap_or_default();
                let base = full
                    .strip_suffix(&format!("({reading})"))
                    .unwrap_or(&full)
                    .to_string();
                out.push((base, reading));
            }
            out
        }

        let front_settled = wait_until(
            || {
                wrapper
                    .query_selector("[data-testid=\"acquaintance-training-front\"] rt")
                    .ok()
                    .flatten()
                    .is_some()
            },
            40,
            25,
        )
        .await;
        assert!(front_settled, "front translator must settle with ruby");
        let front_el = wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"]")
            .unwrap()
            .expect("front renders");
        let front_pairs = ruby_pairs(&front_el);

        // Act: раскрыть ответ
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        let answer_settled = wait_until(
            || {
                wrapper
                    .query_selector("[data-testid=\"acquaintance-training-answer\"] rt")
                    .ok()
                    .flatten()
                    .is_some()
            },
            40,
            25,
        )
        .await;
        assert!(answer_settled, "answer furigana must settle with ruby");
        let answer_el = wrapper
            .query_selector("[data-testid=\"acquaintance-training-answer\"]")
            .unwrap()
            .expect("answer renders");
        let answer_text = answer_el.text_content().unwrap_or_default();

        // Assert: один источник — пары (сегмент, чтение) сторон совпадают
        // по токенам; перевод на месте; emphasis-маркеров в JP-строке
        // ответа нет.
        let answer_pairs = ruby_pairs(&answer_el);
        assert!(
            !front_pairs.is_empty(),
            "front must render ruby pairs; got none"
        );
        assert_eq!(
            answer_pairs, front_pairs,
            "front and answer must share (segment, reading) pairs"
        );
        assert!(
            front_pairs.contains(&("彼".to_string(), "カレ".to_string())),
            "token pair for 彼 must bind カレ; got: {front_pairs:?}"
        );
        reset_precomputed_store();
        assert!(
            answer_text.contains("He is a student."),
            "translation paragraph must render in the answer; got: {answer_text}"
        );
        assert!(
            !answer_text.contains('*'),
            "answer JP line renders without emphasis markers (named loss pinned); got: {answer_text}"
        );
    }

    #[wasm_bindgen_test]
    async fn training_reverse_front_hides_audio_button_until_answer() {
        // Arrange: рука из слова, переведённая в Reverse доменными вызовами
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        let mut hand = origa::domain::AcquaintanceHand::new(vec![(
            card_id,
            origa::domain::CardType::Vocabulary,
        )])
        .unwrap();
        for _ in 0..3 {
            hand.record_answer(card_id, true).unwrap();
        }
        assert!(hand.advance_subphase_if_words_done());
        ctx.state.update(|state| state.hand = Some(hand));
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec!["читать".to_string()],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Фронт Reverse показывает перевод — JP скрыта, кнопки нет.
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_none(),
            "Reverse-фронт: кнопка озвучки скрыта (не подсказывает ответ)"
        );

        // Act: раскрыть ответ — японская сторона на экране.
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "Reverse-ответ: японская сторона видна — кнопка доступна"
        );
    }

    /// uwuwu#2250, срез 1: обратный фронт тренировки при пустом векторе
    /// переводов показывает подпись, а не пустой вопрос.
    #[wasm_bindgen_test]
    async fn reverse_front_with_no_translations_shows_no_translation_label() {
        // Arrange: рука слова, переведённая в Reverse доменными вызовами
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        let mut hand = origa::domain::AcquaintanceHand::new(vec![(
            card_id,
            origa::domain::CardType::Vocabulary,
        )])
        .unwrap();
        for _ in 0..3 {
            hand.record_answer(card_id, true).unwrap();
        }
        assert!(hand.advance_subphase_if_words_done());
        ctx.state.update(|state| state.hand = Some(hand));
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec![],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert
        let front = wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"]")
            .unwrap()
            .expect("training front renders");
        let text = front.text_content().unwrap_or_default();
        assert!(
            text.contains("(нет перевода)") || text.contains("(no translation)"),
            "пустой вопрос обратного фронта обязан показать подпись; got: {text}"
        );
    }

    /// uwuwu#2250, срез 1: ответ тренировки (forward) при пустом векторе
    /// переводов показывает подпись под словом.
    #[wasm_bindgen_test]
    async fn training_answer_with_no_translations_shows_no_translation_label() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Vocabulary,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec![],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert
        let answer = wrapper
            .query_selector("[data-testid=\"acquaintance-training-answer\"]")
            .unwrap()
            .expect("training answer renders after reveal");
        let text = answer.text_content().unwrap_or_default();
        assert!(
            text.contains("(нет перевода)") || text.contains("(no translation)"),
            "пустой ответ тренировки обязан показать подпись; got: {text}"
        );
    }

    /// uwuwu#2250 (tester): ответ аудио-фронта при пустом векторе
    /// переводов показывает слово и подпись «нет перевода».
    #[wasm_bindgen_test]
    async fn training_audio_front_answer_with_no_translations_shows_label() {
        // Arrange: как в training_answer_*, но аудио-фронт выставлен руками.
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Vocabulary,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec![],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;
        ctx.audio_front.set(true);
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: слово + подпись, а не пустое место под словом.
        let answer = wrapper
            .query_selector("[data-testid=\"acquaintance-training-answer\"]")
            .unwrap()
            .expect("training answer renders after reveal");
        let text = answer.text_content().unwrap_or_default();
        assert!(
            text.contains("読む"),
            "ответ аудио-фронта показывает слово; got: {text}"
        );
        assert!(
            text.contains("(нет перевода)") || text.contains("(no translation)"),
            "пустой ответ аудио-фронта обязан показать подпись; got: {text}"
        );
    }

    /// Ответ аудио-фронта показывает слово + перевод (слова на вопросе не
    /// было — только звук); повтор — кнопкой в шапке: кнопка шапки видна
    /// на ответе, кнопка повтора в теле фронта скрыта (дубль афордансов
    /// убран).
    #[wasm_bindgen_test]
    async fn training_audio_front_answer_shows_word_translation_and_header_replay() {
        use leptos_icons::Icon;
        // Arrange: рука из одного слова в Forward-подфазе
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Vocabulary,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec!["читать".to_string()],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! {
                <div>
                    <AcquaintanceHeaderStrip />
                    <AcquaintanceView />
                    <div data-testid="ref-lu-play-training">
                        <Icon icon=icondata::LuPlay width="1.5em" height="1.5em" />
                    </div>
                </div>
            }
            .into_any()
        });
        tick().await;

        // Аудио-фронт выставляется руками: случайный бросок монеты в
        // тесте не участвует (Effect монеты триггерится только сменой
        // показа — reveal её не перебрасывает).
        ctx.audio_front.set(true);
        tick().await;

        // Фронт: кнопки шапки нет (JP скрыта), в теле — кнопка повтора.
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_none(),
            "аудио-фронт: кнопка шапки скрыта до раскрытия"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-front-play\"]")
                .unwrap()
                .is_some(),
            "аудио-фронт: кнопка повтора в теле до раскрытия"
        );

        // #2647 slice 7: lesson-копия кнопки — квадратная с рамкой 1px
        // и иконкой LuPlay (не LuVolume2, не rounded-full).
        {
            let front_btn = wrapper
                .query_selector("[data-testid=\"acquaintance-audio-front-play\"]")
                .unwrap()
                .unwrap();
            let class = front_btn.get_attribute("class").unwrap_or_default();
            assert!(
                !class.contains("rounded-full"),
                "training front audio button must be square; got: {class}"
            );
            assert!(
                class.split_whitespace().any(|c| c == "border"),
                "training front audio button must carry the 1px border width class; got: {class}"
            );
            assert!(
                class.contains("border-[var(--border-dark)]"),
                "training front audio button must carry the 1px frame class; got: {class}"
            );
            let btn_svg = front_btn.query_selector("svg").unwrap().unwrap();
            let reference = wrapper
                .query_selector("[data-testid=\"ref-lu-play-training\"]")
                .unwrap()
                .unwrap();
            let ref_svg = reference.query_selector("svg").unwrap().unwrap();
            assert_eq!(
                btn_svg.inner_html(),
                ref_svg.inner_html(),
                "training front audio icon must be LuPlay",
            );
        }

        // Act: раскрыть ответ (кнопка и Space делят хендлер do_reveal).
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: ответ — слово и перевод.
        let answer = wrapper
            .query_selector("[data-testid=\"acquaintance-training-answer\"]")
            .unwrap()
            .expect("answer side renders after reveal");
        let text = answer.text_content().unwrap();
        assert!(
            text.contains("読む") && text.contains("читать"),
            "ответ аудио-фронта = слово + перевод; got: {text}"
        );

        // Повтор — только кнопкой шапки: она видна, кнопка тела скрыта.
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "ответ аудио-фронта: кнопка озвучки шапки видна"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-front-play\"]")
                .unwrap()
                .is_none(),
            "ответ аудио-фронта: кнопка повтора в теле скрыта"
        );

        // Хинт «Прослушайте слово» — часть вопроса, не ответа: фронт
        // аудио-карты на стороне ответа пуст (юзер-репорт). Хинт —
        // единственный текст аудио-фронта, поэтому проверка через
        // пустоту текста локале-независима.
        let front = wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"]")
            .unwrap()
            .expect("front stays mounted (dimmed) on the answer side");
        assert!(
            front.text_content().unwrap().trim().is_empty(),
            "ответ аудио-фронта: хинт «Прослушайте слово» скрыт; got: {:?}",
            front.text_content()
        );
    }

    #[wasm_bindgen_test]
    async fn training_reveals_answer_and_rating_buttons_with_hints() {
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        let hand = origa::domain::AcquaintanceHand::new(vec![(
            card_id,
            origa::domain::CardType::Vocabulary,
        )])
        .unwrap();
        ctx.state.update(|state| state.hand = Some(hand));
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "\u{732b}".to_string(),
            pos_label: None,
            translations: vec!["\u{43a}\u{43e}\u{448}\u{43a}\u{430}".to_string()],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            view! { <TrainingBody ctx=c2.clone() /> }.into_any()
        });
        tick().await;

        // Фронт виден, ответа ещё нет.
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-front\"]")
                .unwrap()
                .is_some(),
            "фронт тренировки отрендерен"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-answer\"]")
                .unwrap()
                .is_none()
        );

        // Раскрытие по кнопке. Хинт Space читаем до клика: после раскрытия
        // кнопка скрывается вместе с фронтом.
        let reveal = wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap();
        let reveal_text = reveal.text_content().unwrap();
        assert!(
            reveal_text.contains("Space") || reveal_text.contains("Пробел"),
            "хинт Space на раскрытии, got: {reveal_text}"
        );
        reveal.click();
        tick().await;

        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-answer\"]")
                .unwrap()
                .is_some(),
            "ответ раскрыт после клика"
        );

        let remember = wrapper
            .query_selector("[data-testid=\"acquaintance-rating-remember\"]")
            .unwrap()
            .unwrap();
        let text = remember.text_content().unwrap();
        assert!(
            text.contains("[2]"),
            "хинт [2] должен быть на кнопке «Помню», got: {text}"
        );

        let dont_know_text = wrapper
            .query_selector("[data-testid=\"acquaintance-rating-dont-know\"]")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap();
        assert!(dont_know_text.contains("[1]"), "хинт [1] на «Не помню»");
    }

    #[wasm_bindgen_test]
    async fn completed_hand_opens_reviews_immediately() {
        // Итогового экрана нет: закрытие руки сразу возвращает ревью урока.
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Kanji,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: None,
            kun_readings: None,
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Три «помню» закрывают критерий кандзи — HandCompleted.
        for _ in 0..3 {
            wrapper
                .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
            wrapper
                .query_selector("[data-testid=\"acquaintance-rating-remember\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
        }

        // Переходный экран: закрытая рука сначала объясняет, что дальше.
        // Stage=Completed выставляется ПОСЛЕ завершения персистенции руки
        // (фикс #462: сейв до Completed). Персистенция — IDB-макротаск,
        // поэтому кроме tick (микротаски) ждём реальные 10мс таймером,
        // иначе event loop не дойдёт до коммита транзакции.
        let mut persisted = false;
        for _ in 0..100 {
            if ctx.state.get_untracked().stage == AcquaintanceStage::Completed {
                persisted = true;
                break;
            }
            tick().await;
            gloo_timers::future::TimeoutFuture::new(10).await;
        }
        assert!(
            persisted,
            "persistence poll exhausted (~1s): stage never reached Completed — \
             the hand-close IDB write did not settle"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-completed\"]")
                .unwrap()
                .is_some(),
            "переходный экран отрендерен"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-to-reviews-btn\"]")
                .unwrap()
                .is_some(),
            "кнопка «К повторению» на месте"
        );

        // Act: продолжить к повторению.
        wrapper
            .query_selector("[data-testid=\"acquaintance-to-reviews-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: префаза ушла, ревью открывается.
        assert_eq!(
            ctx.state.get_untracked().stage,
            AcquaintanceStage::Inactive,
            "кнопка переводит к ревью урока"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training\"]")
                .unwrap()
                .is_none(),
            "тренировка исчезает после закрытия руки"
        );
    }

    #[wasm_bindgen_test]
    async fn completed_hand_counts_its_cards_in_lesson_review_count() {
        // Юзер-репорт: урок из одной руки показывал «Пройдено: 0» —
        // карты руки должны входить в счётчик экрана завершения.
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Kanji,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: None,
            kun_readings: None,
        }]);

        // Контекст урока с наблюдаемым lesson_state: complete_hand
        // начисляет карты руки в review_count.
        use crate::pages::lesson::lesson_state::LessonState;
        let lesson_state = RwSignal::new(LessonState::default());
        let lesson_ctx = crate::pages::lesson::LessonContext {
            repository: crate::repository::HybridUserRepository::new(),
            lesson_state,
            is_completed: RwSignal::new(false),
            reload_trigger: RwSignal::new(0),
            is_muted: RwSignal::new(false),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            audio_mode_active: Memo::new(|_| false),
        };

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(lesson_ctx);
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Три «помню» закрывают критерий кандзи — рука завершается.
        for _ in 0..3 {
            wrapper
                .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
            wrapper
                .query_selector("[data-testid=\"acquaintance-rating-remember\"]")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
            tick().await;
        }

        // Персистенция — IDB-макротаск: ждём Completed реальными тиками.
        let mut persisted = false;
        for _ in 0..100 {
            if ctx.state.get_untracked().stage == AcquaintanceStage::Completed {
                persisted = true;
                break;
            }
            tick().await;
            gloo_timers::future::TimeoutFuture::new(10).await;
        }
        assert!(
            persisted,
            "stage never reached Completed: hand-close IDB write did not settle"
        );

        assert_eq!(
            lesson_state.get_untracked().review_count,
            1,
            "карта руки начислена в «Пройдено» урока"
        );
    }
}

mod mixed_hand_regression {
    use super::*;
    use crate::pages::lesson::acquaintance_state::{
        AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, AcquaintanceState,
    };
    use crate::pages::lesson::training_view::TrainingBody;
    use ulid::Ulid;

    fn acq_context() -> AcquaintanceContext {
        let state = RwSignal::new(AcquaintanceState::default());
        state.update(|s| s.stage = AcquaintanceStage::Training);
        AcquaintanceContext {
            repository: crate::repository::HybridUserRepository::new(),
            state,
            slides: RwSignal::new(Vec::new()),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            current_card: RwSignal::new(None),
            showing_answer: RwSignal::new(false),
            audio_front: RwSignal::new(false),
            acquaintance_randomizer: test_acquaintance_randomizer(),
            coin_randomizer: test_coin_randomizer(),
        }
    }

    fn mount_training(ctx: &AcquaintanceContext) -> web_sys::Element {
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <TrainingBody ctx=c2.clone() /> }.into_any()
        });
        wrapper
    }

    /// Живой баг-репорт (rc3, issue #415): рука из шести счётных
    /// суффиксов и двух слов «застревает» — смена на РУ→ЯП не наступает
    /// и рука не закрывается. Прогоняем полный тренировочный флоу
    /// кликами: каждый «Помню» идёт через реальный after_answer.
    #[wasm_bindgen_test]
    async fn six_counters_two_words_hand_reaches_reverse_and_completes() {
        let ctx = acq_context();
        let counters: Vec<Ulid> = (0..6).map(|_| Ulid::new()).collect();
        let words: Vec<Ulid> = (0..2).map(|_| Ulid::new()).collect();

        let mut entries: Vec<(Ulid, origa::domain::CardType)> = counters
            .iter()
            .map(|&id| (id, origa::domain::CardType::Counter))
            .collect();
        entries.extend(
            words
                .iter()
                .map(|&id| (id, origa::domain::CardType::Vocabulary)),
        );
        ctx.state.update(|state| {
            state.hand = Some(origa::domain::AcquaintanceHand::new(entries).unwrap());
        });

        let mut slides = Vec::new();
        for &id in counters.iter() {
            slides.push(AcquaintanceSlideData::Counter {
                card_id: id,
                suffix: "本".to_string(),
                meaning: "длинные предметы".to_string(),
                table: Vec::new(),
            });
        }
        for &id in words.iter() {
            slides.push(AcquaintanceSlideData::Vocabulary {
                card_id: id,
                word: "ねこ".to_string(),
                pos_label: None,
                translations: vec!["кошка".to_string()],
            });
        }
        ctx.slides.set(slides);

        let wrapper = mount_training(&ctx);
        tick().await;

        // Полный флоу: раскрываем и отвечаем «Помню»最多 200 раз —
        // рука обязана пройти Forward, смениться на Reverse и закрыться.
        // Каждый клик ждёт свою кнопку: advance и окно финиша руки
        // асинхронны (persist), кнопки исчезают и появляются.
        let wait_and_click = |sel: &'static str| async {
            for _ in 0..200 {
                if let Some(el) = wrapper
                    .query_selector(sel)
                    .ok()
                    .flatten()
                    .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
                {
                    el.click();
                    return true;
                }
                gloo_timers::future::TimeoutFuture::new(10).await;
            }
            false
        };

        let mut reached_reverse = false;
        let mut completed = false;
        for _ in 0..200 {
            if ctx.state.get_untracked().stage == AcquaintanceStage::Completed {
                completed = true;
                break;
            }
            if !reached_reverse
                && ctx
                    .state
                    .get_untracked()
                    .hand
                    .as_ref()
                    .and_then(|h| h.subphase())
                    == Some(origa::domain::AcquaintanceSubphase::Reverse)
            {
                reached_reverse = true;
            }
            assert!(
                wait_and_click("[data-testid=\"acquaintance-reveal-btn\"]").await,
                "кнопка раскрытия так и не появилась — рука застряла"
            );
            tick().await;
            assert!(
                wait_and_click("[data-testid=\"acquaintance-rating-remember\"]").await,
                "кнопка «Помню» так и не появилась — рука застряла"
            );
            tick().await;
            // Persist завершения руки асинхронен: ждём либо следующую
            // кнопку, либо Completed — что раньше.
            for _ in 0..200 {
                if ctx.state.get_untracked().stage == AcquaintanceStage::Completed {
                    completed = true;
                    break;
                }
                if wrapper
                    .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
                    .ok()
                    .flatten()
                    .is_some()
                {
                    break;
                }
                gloo_timers::future::TimeoutFuture::new(10).await;
            }
        }
        assert!(
            completed,
            "цикл исчерпан: stage={:?}",
            ctx.state.get_untracked().stage
        );

        assert!(
            reached_reverse,
            "подфаза обязана смениться на РУ→ЯП после закрытия Forward-критериев"
        );
        assert_eq!(
            ctx.state.get_untracked().stage,
            AcquaintanceStage::Completed,
            "рука из 6 счётчиков + 2 слов обязана закрыться"
        );
    }
}

mod acquaintance_training_fronts {
    use super::*;
    use crate::pages::lesson::acquaintance_state::{
        AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, AcquaintanceState,
    };
    use crate::pages::lesson::acquaintance_view::{AcquaintanceHeaderStrip, AcquaintanceView};
    use crate::pages::lesson::training_view::TrainingBody;
    use crate::ui_components::ReadingItem;
    use ulid::Ulid;

    /// The grammar front renders through TranslatorText, whose async
    /// pipeline hits the network-backed tokenizer path in a bare test
    /// environment. Installing a precomputed entry for the exact front
    /// string routes the component through its offline branch (#521
    /// precompute contract) — no CDN dictionary fetch — and the text
    /// settles after a tick. Poll bounded for robustness.
    async fn translated_front_text(wrapper: &web_sys::Element) -> String {
        let front = wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"]")
            .unwrap()
            .expect("training front renders");
        for _ in 0..10 {
            crate::utils::yield_to_browser().await;
            tick().await;
            let loader = front.query_selector("[data-testid=\"translator-dict-loading\"]");
            if loader.is_ok_and(|l| l.is_none()) {
                return front.text_content().unwrap_or_default();
            }
        }
        front.text_content().unwrap_or_default()
    }

    /// Offline tokenizer entry for one exact JP string (surface kept
    /// verbatim so the front projection matches the input).
    fn install_front_precompute(text: &str) {
        use origa::domain::{
            PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
        };
        install_precomputed_entry(
            text,
            PrecomputedEntry {
                furigana_spans: vec![],
                tokens: vec![PrecomputedToken {
                    surface: text.to_string(),
                    base: text.to_string(),
                    reading: text.to_string(),
                    pos: PartOfSpeech::Noun,
                }],
            },
        );
    }

    fn acq_context() -> AcquaintanceContext {
        let state = RwSignal::new(AcquaintanceState::default());
        state.update(|s| s.stage = AcquaintanceStage::Training);
        AcquaintanceContext {
            repository: crate::repository::HybridUserRepository::new(),
            state,
            slides: RwSignal::new(Vec::new()),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            current_card: RwSignal::new(None),
            showing_answer: RwSignal::new(false),
            audio_front: RwSignal::new(false),
            acquaintance_randomizer: test_acquaintance_randomizer(),
            coin_randomizer: test_coin_randomizer(),
        }
    }

    fn mount_training(ctx: &AcquaintanceContext) -> web_sys::Element {
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <TrainingBody ctx=c2.clone() /> }.into_any()
        });
        wrapper
    }

    #[wasm_bindgen_test]
    async fn kanji_front_shows_only_the_character() {
        // Arrange
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Kanji,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: Some(vec![ReadingItem {
                reading: "みょう".to_string(),
                freq: 100,
                is_rare: false,
            }]),
            kun_readings: None,
        }]);

        // Act
        let wrapper = mount_training(&ctx);
        tick().await;

        // Assert: во фронте только знак — значение и чтения не утекают
        let front = wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"]")
            .unwrap()
            .unwrap();
        let text = front.text_content().unwrap();
        assert!(text.contains("明"), "знак во фронте, got: {text}");
        assert!(
            !text.contains("свет") && !text.contains("みょう"),
            "значение и чтения — ответ, не фронт; got: {text}"
        );
    }

    #[wasm_bindgen_test]
    async fn kanji_answer_shows_meaning_and_readings() {
        // Arrange
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Kanji,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: Some(vec![ReadingItem {
                reading: "みょう".to_string(),
                freq: 100,
                is_rare: false,
            }]),
            kun_readings: Some(vec![ReadingItem {
                reading: "あか".to_string(),
                freq: 50,
                is_rare: false,
            }]),
        }]);

        // Act
        let wrapper = mount_training(&ctx);
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: ответ раскрывает и значения, и оба чтения
        let answer = wrapper
            .query_selector("[data-testid=\"acquaintance-training-answer\"]")
            .unwrap()
            .unwrap();
        let text = answer.text_content().unwrap();
        assert!(text.contains("свет"), "значение в ответе, got: {text}");
        assert!(text.contains("みょう"), "ОН-чтение в ответе, got: {text}");
        assert!(text.contains("あか"), "КУН-чтение в ответе, got: {text}");
    }

    #[wasm_bindgen_test]
    async fn grammar_front_shows_japanese_example_without_translation_or_meaning() {
        // Arrange
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Grammar,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "утверждение с です".to_string(),
            how_to_form: String::new(),
            examples: "```\n私は学生です。\nI am a student.\n```".to_string(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act
        let wrapper = mount_training(&ctx);
        install_front_precompute("私は学生です。");
        tick().await;

        // Assert: фронт — японская строка примера; ни перевод, ни смысл
        let text = translated_front_text(&wrapper).await;
        assert!(
            text.contains("私は学生です。"),
            "японский пример во фронте, got: {text}"
        );
        assert!(
            !text.contains("I am a student") && !text.contains("утверждение"),
            "перевод примера и смысл — ответ; got: {text}"
        );
    }

    #[wasm_bindgen_test]
    async fn grammar_answer_shows_meaning_and_full_example() {
        // Arrange
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Grammar,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "утверждение с です".to_string(),
            how_to_form: String::new(),
            examples: "```\n私は学生です。\nI am a student.\n```".to_string(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act
        let wrapper = mount_training(&ctx);
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: смысл + полный пример с переводом
        let answer = wrapper
            .query_selector("[data-testid=\"acquaintance-training-answer\"]")
            .unwrap()
            .unwrap();
        let text = answer.text_content().unwrap();
        assert!(
            text.contains("утверждение с です"),
            "смысл в ответе, got: {text}"
        );
        assert!(
            text.contains("I am a student"),
            "перевод примера в ответе, got: {text}"
        );
    }

    #[wasm_bindgen_test]
    async fn grammar_front_without_examples_falls_back_to_title() {
        // Arrange: 7 из 515 карточек контента имеют пустые examples
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Grammar,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～たことがある".to_string(),
            short_description: "опыт".to_string(),
            how_to_form: String::new(),
            examples: String::new(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act
        let wrapper = mount_training(&ctx);
        install_front_precompute("～たことがある");
        tick().await;

        // Assert: фронт — заголовок конструкции; смысл скрыт до раскрытия
        let text = translated_front_text(&wrapper).await;
        assert!(
            text.contains("～たことがある"),
            "фолбэк на заголовок, got: {text}"
        );
        assert!(!text.contains("опыт"), "смысл не утекает, got: {text}");
    }

    /// Грамматика не приглушается на стороне ответа: её фронт — японский
    /// пример, носитель правила, а не вопрос-подсказка (K-итерация).
    #[wasm_bindgen_test]
    async fn grammar_answer_keeps_front_undimmed() {
        // Arrange
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Grammar,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "утверждение с です".to_string(),
            how_to_form: String::new(),
            examples: "```\n私は学生です。\nI am a student.\n```".to_string(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act
        let wrapper = mount_training(&ctx);
        install_front_precompute("私は学生です。");
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: обёртка фронта без front-dimmed — пример читается в
        // полную силу рядом с раскрытым смыслом
        assert!(
            wrapper.query_selector(".front-dimmed").unwrap().is_none(),
            "фронт грамматики не приглушается на стороне ответа"
        );
    }

    /// Озвучка грамматики в тренировке (юзер-репорт: карточка с примером
    /// без озвучки): JP-строка фронта на экране и до, и после раскрытия —
    /// кнопка шапки доступна в обоих состояниях. Рука без слов проходит
    /// тренировку с subphase = None — видимость от подфазы не зависит.
    #[wasm_bindgen_test]
    async fn grammar_training_audio_button_visible_on_front_and_answer() {
        // Arrange
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Grammar,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "утверждение с です".to_string(),
            how_to_form: String::new(),
            examples: "```\n私は学生です。\nI am a student.\n```".to_string(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: фронт — JP-пример на экране, кнопка озвучки доступна
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "фронт грамматики: JP-пример на экране — кнопка озвучки видна"
        );

        // Act: раскрыть ответ (кнопка и Space делят хендлер do_reveal)
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: пример остаётся на экране рядом с ответом — кнопка тоже
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "ответ грамматики: фронт-пример не скрыт — кнопка остаётся"
        );
    }

    /// Ответ грамматики предлагает раскрыть полное правило — та же кнопка
    /// «Подробнее», что в обычном уроке (K-итерация). Тело раскрывается по
    /// клику; в wasm-окружении словарь грамматики не загружен, поэтому
    /// проверяется аффорданс (кнопка видима и кликается без паники),
    /// полнота контента — e2e.
    #[wasm_bindgen_test]
    async fn grammar_answer_offers_rule_details_expand() {
        // Arrange
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Grammar,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "утверждение с です".to_string(),
            how_to_form: String::new(),
            examples: "```\n私は学生です。\nI am a student.\n```".to_string(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act: раскрыть ответ, затем нажать «Подробнее»
        let wrapper = mount_training(&ctx);
        install_front_precompute("私は学生です。");
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;
        let details = wrapper
            .query_selector("[data-testid=\"acquaintance-grammar-details\"]")
            .unwrap()
            .expect("блок «Подробнее» на ответе грамматики");
        let expand_btn = details
            .query_selector("button")
            .unwrap()
            .expect("кнопка раскрытия правила");
        expand_btn
            .clone()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        // Assert: аффорданс есть и переживает клик (без паники на
        // отсутствующем словаре)
        assert!(
            !expand_btn.text_content().unwrap().is_empty(),
            "кнопка «Подробнее» жива после клика"
        );
    }

    /// Диспетч клавиши на document: глобальный слушатель TrainingBody —
    /// производственный вход в матрицу Space/Enter ([1]/[2]).
    fn press_key(key: &str) {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        let event = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("keydown event");
        web_sys::window()
            .expect("window")
            .document()
            .expect("document")
            .dispatch_event(&event)
            .expect("dispatch keydown");
    }

    /// Протухший аудио-фронт не доживает до Reverse-подфазы: монета
    /// бросается эффектом на каждый показ, а resolve_audio_front
    /// гарантирует текстовый фронт на Reverse — иначе Space озвучил бы
    /// слово-ответ (утечка голосом) вместо раскрытия.
    #[wasm_bindgen_test]
    async fn stale_audio_front_resets_to_text_on_reverse_subphase() {
        // Arrange: рука из слова в Reverse (закрыли Forward доменными
        // вызовами); сигнал предзадан true — как после аудио-фронта Forward
        let ctx = acq_context();
        let card_id = Ulid::new();
        let mut hand = origa::domain::AcquaintanceHand::new(vec![(
            card_id,
            origa::domain::CardType::Vocabulary,
        )])
        .unwrap();
        for _ in 0..3 {
            hand.record_answer(card_id, true).unwrap();
        }
        assert!(hand.advance_subphase_if_words_done());
        ctx.state.update(|state| state.hand = Some(hand));
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec!["читать".to_string()],
        }]);
        ctx.audio_front.set(true);

        let wrapper = mount_training(&ctx);
        tick().await;

        // Effect монеты перезаписал протухший true: Reverse — текст.
        assert!(
            !ctx.audio_front.get_untracked(),
            "аудио-фронт недостижим на Reverse-подфазе"
        );

        // Act: Space до раскрытия — на текстовом фронте это Reveal.
        press_key(" ");
        tick().await;

        // Assert: ответ раскрылся (не ReplayAudio).
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-answer\"]")
                .unwrap()
                .is_some(),
            "Space на текстовом Reverse-фронте раскрывает ответ"
        );
    }

    /// Протухший аудио-фронт не доживает до несловесной карты: кандзи не
    /// участвует в монете — иначе Space уходит в ReplayAudio (который на
    /// кандзи молчит) и «Показать ответ» ломается.
    #[wasm_bindgen_test]
    async fn stale_audio_front_resets_to_text_on_non_word_card() {
        // Arrange: рука из кандзи; сигнал предзадан true — как после
        // аудио-фронта слова, показывавшегося предыдущей картой круга
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Kanji,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: None,
            kun_readings: None,
        }]);
        ctx.audio_front.set(true);

        let wrapper = mount_training(&ctx);
        tick().await;

        // Effect монеты перезаписал протухший true: кандзи — текст.
        assert!(
            !ctx.audio_front.get_untracked(),
            "аудио-фронт недостижим на несловесной карте"
        );

        // Act: Space до раскрытия — на текстовом фронте это Reveal.
        press_key(" ");
        tick().await;

        // Assert: ответ раскрылся (не ReplayAudio).
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-training-answer\"]")
                .unwrap()
                .is_some(),
            "Space на текстовом фронте кандзи раскрывает ответ"
        );
    }

    /// K-итерация: смена подфазы на живом пути `finish_answer` — после
    /// SwitchedSubphase ротация перестраивается из кандидатов НОВОЙ
    /// подфазы, и кандзи в Reverse-показах больше не встречается.
    /// Ловит именно баг «фильтр только при маунте»: рука стартует в
    /// Forward, смена происходит по ходу ответов.
    #[wasm_bindgen_test]
    async fn reverse_rotation_after_subphase_switch_drops_nonword_cards() {
        // Arrange: смешанная рука — слово + кандзи; оба закроют критерий
        // успешными ответами через производственный UI
        let ctx = acq_context();
        let word_id = Ulid::new();
        let kanji_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![
                    (word_id, origa::domain::CardType::Vocabulary),
                    (kanji_id, origa::domain::CardType::Kanji),
                ])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![
            AcquaintanceSlideData::Vocabulary {
                card_id: word_id,
                word: "読む".to_string(),
                pos_label: None,
                translations: vec!["читать".to_string()],
            },
            AcquaintanceSlideData::Kanji {
                card_id: kanji_id,
                kanji: "明".to_string(),
                name: "свет".to_string(),
                radicals: None,
                example_words: None,
                on_readings: None,
                kun_readings: None,
            },
        ]);

        // Act: гоним цикл reveal → «Помню», собирая показы Reverse-фазы
        let wrapper = mount_training(&ctx);
        tick().await;
        let mut reverse_showings: Vec<String> = Vec::new();
        for _ in 0..60 {
            let subphase = ctx.state.get().hand.as_ref().and_then(|h| h.subphase());
            let word_closed = ctx
                .state
                .get()
                .hand
                .as_ref()
                .and_then(|h| h.entry(word_id))
                .is_some_and(|entry| {
                    entry.progress_in(Some(origa::domain::AcquaintanceSubphase::Reverse)) >= 3
                });
            if subphase == Some(origa::domain::AcquaintanceSubphase::Reverse) {
                if word_closed {
                    break;
                }
                if let Some(id) = current_training_card_id(&wrapper) {
                    reverse_showings.push(id);
                }
            }

            if let Some(btn) = wrapper
                .query_selector("[data-testid=\"acquaintance-reveal-btn\"]")
                .unwrap()
            {
                btn.dyn_into::<web_sys::HtmlElement>().unwrap().click();
                tick().await;
            }
            if let Some(btn) = wrapper
                .query_selector("[data-testid=\"acquaintance-rating-remember\"]")
                .unwrap()
            {
                btn.dyn_into::<web_sys::HtmlElement>().unwrap().click();
                tick().await;
            }
        }

        // Assert: Reverse-показы были и все — только слово
        assert!(
            !reverse_showings.is_empty(),
            "Reverse-фаза достигнута и показы собраны"
        );
        assert!(
            reverse_showings.iter().all(|id| id == &word_id.to_string()),
            "после смены подфазы кандзи не показывается; got: {reverse_showings:?}"
        );
    }

    fn current_training_card_id(wrapper: &web_sys::Element) -> Option<String> {
        wrapper
            .query_selector("[data-testid=\"acquaintance-training\"]")
            .unwrap()?
            .get_attribute("data-card-id")
            .filter(|id| !id.is_empty())
    }

    /// Детерминированная проверка audio-ветки рендера: сигнал пишется
    /// руками — Effect монеты перезапускается только по смене показа
    /// (current_id/rotation_index не трогаем), случайный бросок в тест
    /// не участвует. Инвариант: аудио-фронт прячет текст слова и рендерит
    /// кнопку повтора; текстовый фронт — наоборот.
    #[wasm_bindgen_test]
    async fn audio_front_signal_hides_word_text_and_shows_replay_button() {
        // Arrange: рука из одного слова, подфаза Forward
        let ctx = acq_context();
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Vocabulary,
                )])
                .unwrap(),
            )
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec!["читать".to_string()],
        }]);

        let wrapper = mount_training(&ctx);
        tick().await;

        // Act: аудио-фронт
        ctx.audio_front.set(true);
        tick().await;

        // Assert: текст слова скрыт, кнопка повтора отрендерена
        let front = wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"]")
            .unwrap()
            .unwrap();
        let text = front.text_content().unwrap();
        assert!(
            !text.contains("読む"),
            "аудио-фронт прячет текст слова, got: {text}"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-front-play\"]")
                .unwrap()
                .is_some(),
            "аудио-фронт рендерит кнопку повтора"
        );

        // Act: текстовый фронт
        ctx.audio_front.set(false);
        tick().await;

        // Assert: слово видно, кнопки нет
        let front = wrapper
            .query_selector("[data-testid=\"acquaintance-training-front\"]")
            .unwrap()
            .unwrap();
        let text = front.text_content().unwrap();
        assert!(text.contains("読む"), "текстовый фронт показывает слово");
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-front-play\"]")
                .unwrap()
                .is_none(),
            "текстовый фронт без кнопки повтора"
        );
    }
}

mod acquaintance_presentation {
    use super::*;
    use crate::pages::lesson::acquaintance_state::{
        AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, AcquaintanceState,
    };
    use crate::pages::lesson::acquaintance_view::AcquaintanceHeaderStrip;
    use crate::pages::lesson::acquaintance_view::AcquaintanceView;
    use crate::ui_components::ReadingItem;
    use ulid::Ulid;

    fn acq_context(stage: AcquaintanceStage) -> AcquaintanceContext {
        let state = RwSignal::new(AcquaintanceState::default());
        state.update(|s| s.stage = stage);
        AcquaintanceContext {
            repository: crate::repository::HybridUserRepository::new(),
            state,
            slides: RwSignal::new(Vec::new()),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            current_card: RwSignal::new(None),
            showing_answer: RwSignal::new(false),
            audio_front: RwSignal::new(false),
            acquaintance_randomizer: test_acquaintance_randomizer(),
            coin_randomizer: test_coin_randomizer(),
        }
    }

    fn hand_of(
        card_id: Ulid,
        card_type: origa::domain::CardType,
    ) -> origa::domain::AcquaintanceHand {
        origa::domain::AcquaintanceHand::new(vec![(card_id, card_type)]).unwrap()
    }

    /// Slide content is vertically centered inside the fixed lesson
    /// rectangle (uwuwu#2564 phase 1, ADR-029/031 proportions stay):
    /// the training wrapper carries the centering classes.
    #[wasm_bindgen_test]
    async fn training_slide_content_is_vertically_centered() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Training);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "私".to_string(),
            pos_label: None,
            translations: vec!["я".to_string()],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert
        let training = wrapper
            .query_selector("[data-testid=\"acquaintance-training\"]")
            .unwrap()
            .expect("training body must render");
        let inner = training
            .first_element_child()
            .expect("training body must hold the centering wrapper");
        let class = inner.get_attribute("class").unwrap_or_default();
        assert!(
            class.contains("justify-center") && class.contains("flex-col"),
            "training slide wrapper must center content vertically; got class: {class}"
        );
    }

    /// Same centering on the presentation (acquaintance) path: the
    /// slide wrapper inside [data-testid=acquaintance-slide] carries
    /// the centering classes (uwuwu#2564 phase 1).
    #[wasm_bindgen_test]
    async fn presentation_slide_content_is_vertically_centered() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "私".to_string(),
            pos_label: None,
            translations: vec!["я".to_string()],
        }]);

        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert
        let slide = wrapper
            .query_selector("[data-testid=\"acquaintance-slide\"]")
            .unwrap()
            .expect("presentation slide must render");
        let inner = slide
            .query_selector(":scope > div")
            .unwrap()
            .expect("slide must hold the centering wrapper");
        let class = inner.get_attribute("class").unwrap_or_default();
        assert!(
            class.contains("justify-center") && class.contains("flex-col"),
            "presentation slide wrapper must center content vertically; got class: {class}"
        );
    }

    #[wasm_bindgen_test]
    async fn word_slide_renders_kanji_tooltip() {
        // Arrange: мини-кандзи-словарь (тултип берёт описания из него)
        origa::dictionary::kanji::init_kanji(origa::dictionary::kanji::KanjiData {
            kanji_json: r#"{"kanji":[{"kanji":"私","jlpt":"N5","used_in":100,"description_ru":["я, личное местоимение"],"description_en":[],"radicals":["禾"],"popular_words":[],"on_readings":["シ"],"kun_readings":["わた"]}]}"#.to_string(),
        })
        .expect("mini kanji dict");
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "私".to_string(),
            pos_label: None,
            translations: vec!["я".to_string()],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: кандзи в слове интерактивен — превью как в обычном уроке
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-word-slide\"] .kanji-char-hover")
                .unwrap()
                .is_some(),
            "наведение/тап на кандзи открывает превью"
        );
    }

    /// uwuwu#2250, срез 1: у слова нет перевода в словаре — карточка
    /// презентации обязана показать явную подпись, а не пустую область.
    #[wasm_bindgen_test]
    async fn word_slide_with_no_translations_shows_no_translation_label() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec![],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: подпись «нет перевода» (локаль тестового браузера не
        // фиксирована — принимаем ru/en форму ключа common.no_translation)
        let slide = wrapper
            .query_selector("[data-testid=\"acquaintance-word-slide\"]")
            .unwrap()
            .expect("word slide renders");
        let text = slide.text_content().unwrap_or_default();
        assert!(
            text.contains("(нет перевода)") || text.contains("(no translation)"),
            "пустой вектор переводов обязан показать подпись; got: {text}"
        );
        // uwuwu#920/#2250: подпись несёт явный test-id, а потоковый
        // контейнер переводов при пустом списке не рендерится.
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-no-translation\"]")
                .unwrap()
                .is_some(),
            "no-translation label must carry data-testid acquaintance-no-translation"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-translations\"]")
                .unwrap()
                .is_none(),
            "empty translations must not render a flow container"
        );
    }

    #[wasm_bindgen_test]
    async fn word_slide_with_long_translation_list_renders_flow_text_not_column() {
        // Arrange: слайд слова с восемью переводами (симптом uwuwu#920) —
        // презентационный слой получает уже собранный список и обязан
        // показать его потоком через запятую, а не столбиком li.
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "地".to_string(),
            pos_label: None,
            translations: vec![
                "земля".to_string(),
                "почва".to_string(),
                "суша".to_string(),
                "материк".to_string(),
                "место".to_string(),
                "локация".to_string(),
                "основание".to_string(),
                "база".to_string(),
            ],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: один потоковый текст из восьми переводов, ни одного li,
        // подписи «нет перевода» нет.
        let container = wrapper
            .query_selector("[data-testid=\"acquaintance-translations\"]")
            .unwrap()
            .expect("flow container for a long translation list");
        assert_eq!(
            container.query_selector_all("li").unwrap().length(),
            0,
            "translations must not render as a column of list items"
        );
        assert_eq!(
            container.text_content().unwrap_or_default().trim(),
            "земля, почва, суша, материк, место, локация, основание, база"
        );
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-no-translation\"]")
                .unwrap()
                .is_none(),
            "non-empty translations must not show the no-translation label"
        );
    }

    /// uwuwu#920, NFT-920-1: знакомство не обходит кап W-9. Сырой
    /// словарный список (9 RU-значений фикстуры) обязан пройти через
    /// доменный конструктор на построении слайдов и срезаться до 7 —
    /// презентация свежего списка напрямую этот маршрут не пинит.
    #[wasm_bindgen_test]
    async fn acquaintance_slide_translations_are_capped_by_domain_constructor() {
        use origa::domain::{Card, NativeLanguage, Question, VocabularyCard};

        // Arrange: общая wasm-фикстура словаря (первый вызов побеждает
        // OnceLock; в lesson-группе CI её ставит этот тест), юзер с
        // карточкой слова с девятью переводами.
        crate::ui_components::component_i18n_wasm_tests::install_test_vocabulary();
        let raw = origa::dictionary::vocabulary::get_translations("地", &NativeLanguage::Russian)
            .expect("fixture dictionary must resolve the cap-route word");
        assert_eq!(
            raw.len(),
            9,
            "precondition: fixture word carries nine raw RU senses"
        );
        let mut user = test_user("acq-cap920");
        let study = user
            .create_card(Card::Vocabulary(VocabularyCard::new_with_pos(
                Question::new("地".to_string()).unwrap(),
                None,
                None,
            )))
            .expect("study card created");
        let card_id = *study.card_id();

        // Act: построение слайдов — внутри mount, где reactive scope и
        // executor подняты (init_i18n_context вне mount паникует).
        let slides_cell: std::rc::Rc<std::cell::RefCell<Option<Vec<AcquaintanceSlideData>>>> =
            std::rc::Rc::new(std::cell::RefCell::new(None));
        let cell = std::rc::Rc::clone(&slides_cell);
        let wrapper = create_wrapper();
        mount_with_i18n(&wrapper, move || {
            let i18n = crate::i18n::use_i18n();
            *cell.borrow_mut() = Some(
                super::super::acquaintance_slides::build_acquaintance_slides(
                    &user,
                    &[card_id],
                    NativeLanguage::Russian,
                    &i18n,
                ),
            );
            view! { <div></div> }.into_any()
        });
        tick().await;
        let slides = slides_cell
            .borrow()
            .as_ref()
            .expect("slide builder ran inside the mount")
            .clone();

        // Assert: слайд слова несёт ровно первые семь значений словаря —
        // восьмое и девятое на карточку не доходят.
        assert_eq!(slides.len(), 1, "one vocabulary slide built");
        match &slides[0] {
            AcquaintanceSlideData::Vocabulary { translations, .. } => {
                assert_eq!(
                    translations.join(", "),
                    "земля, почва, суша, материк, место, локация, основание",
                    "acquaintance route must cap raw dictionary senses to seven (W-9)"
                );
            },
            _ => panic!("expected a vocabulary slide"),
        }
    }

    #[wasm_bindgen_test]
    async fn header_strip_has_no_audio_button_only_progress_strip() {
        // Arrange: слайд слова — кнопка озвучки существует, но живёт
        // внутри карточки, а не в стрипе хедера (баг-репорт: кнопка
        // у полосы меняла её ширину — полоса прыгала между картами).
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: None,
            translations: vec!["читать".to_string()],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! {
                <div>
                    <div data-testid="test-acq-header-strip"><AcquaintanceHeaderStrip /></div>
                    <AcquaintanceView />
                </div>
            }
            .into_any()
        });
        tick().await;

        // Assert: кнопка есть, но НЕ в стрипе хедера — стрип содержит
        // только полосу руки.
        let strip = wrapper
            .query_selector("[data-testid=\"test-acq-header-strip\"]")
            .unwrap()
            .unwrap();
        assert!(
            strip
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_none(),
            "в стрипе хедера только полоса — кнопка озвучки там не живёт"
        );
        let view_root = wrapper
            .query_selector("[data-testid=\"acquaintance-view\"]")
            .unwrap()
            .unwrap();
        assert!(
            view_root
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "кнопка озвучки внутри карточки"
        );
    }

    #[wasm_bindgen_test]
    async fn word_slide_shows_pos_tag_and_audio_button() {
        // Arrange: слайд слова с частью речи
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: Some("Глагол".to_string()),
            translations: vec!["читать".to_string()],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: кнопка озвучки отрендерена, POS-тег на месте
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "кнопка озвучки слова отрендерена"
        );
        let pos_tag = wrapper
            .query_selector("[data-testid=\"acquaintance-pos-tag\"]")
            .unwrap()
            .unwrap();
        assert!(pos_tag.text_content().unwrap().contains("Глагол"));
        // Кнопка из тела слайда ушла
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-word-audio\"]")
                .unwrap()
                .is_none(),
            "AudioButtons больше не в теле слайда"
        );
    }

    // Кнопка озвучки живёт ВНУТРИ карточки (правый верхний угол,
    // absolute): владелец 21.11 — «внутрь карточки, правый верхний
    // угол». Прежний дом — ряд чипов над карточкой: flex-wrap при
    // нехватке ширины (мобайл) переносил кнопку на собственную строку,
    // и она висела над карточкой вне связки с ней (баг-репорт 11.11).
    #[wasm_bindgen_test]
    async fn audio_button_lives_inside_card_not_in_tags_row() {
        // Arrange: слайд слова с частью речи
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(hand_of(card_id, origa::domain::CardType::Vocabulary))
        });
        ctx.slides.set(vec![AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "読む".to_string(),
            pos_label: Some("Глагол".to_string()),
            translations: vec!["читать".to_string()],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: кнопка — потомок карточки (acquaintance-card-root),
        // в ряду чипов её нет. AudioButtons рендерит собственный
        // wrapper (.audio-buttons), поэтому абсолютная обёртка кнопки —
        // на два уровня выше самой кнопки.
        let card_root = wrapper
            .query_selector("[data-testid=\"acquaintance-card-root\"]")
            .unwrap()
            .expect("карточка знакомства отрендерена");
        assert!(
            card_root
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "кнопка озвучки внутри карточки (правый верхний угол)"
        );
        let pos_tag = wrapper
            .query_selector("[data-testid=\"acquaintance-pos-tag\"]")
            .unwrap()
            .expect("POS-тег отрендерен");
        let tags_row = pos_tag
            .parent_element()
            .expect("ряд чипов — прямой родитель тега");
        assert!(
            tags_row
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_none(),
            "в ряду чипов кнопки озвучки больше нет"
        );
    }

    #[wasm_bindgen_test]
    async fn audio_button_hidden_on_kanji_slide() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Kanji)));
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: None,
            kun_readings: None,
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: несловесная карта — озвучивать нечего
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_none()
        );
    }

    /// Озвучка грамматики в показе (юзер-репорт: карточка с примером
    /// без озвучки): паттерн — визуальный якорь слайда, доступен кнопкой
    /// в карточке так же, как слово у словарной карты.
    #[wasm_bindgen_test]
    async fn audio_button_visible_on_grammar_slide() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Grammar)));
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "утверждение с です".to_string(),
            how_to_form: String::new(),
            examples: "```\n私は学生です。\nI am a student.\n```".to_string(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-audio-btn\"]")
                .unwrap()
                .is_some(),
            "кнопка озвучки паттерна в карточке слайда грамматики"
        );
    }

    #[wasm_bindgen_test]
    async fn kanji_slide_shows_character_with_animation_and_details() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Kanji)));
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: Some(vec![ReadingItem {
                reading: "みょう".to_string(),
                freq: 100,
                is_rare: false,
            }]),
            kun_readings: None,
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: сам знак с анимацией черт — не только чтения и значения
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-kanji-animation\"]")
                .unwrap()
                .is_some(),
            "знак кандзи отрендерен на слайде"
        );
        let html = wrapper.inner_html();
        assert!(html.contains("みょう"), "чтения остаются на слайде");
        assert!(html.contains("свет"), "значение остаётся на слайде");
    }

    // Статичная версия знака рядом с анимацией: на сложных
    // кандзи одна анимация не даёт зафиксировать форму. Оба элемента —
    // сиблинги одного flex-контейнера (двухколоночная раскладка).
    #[wasm_bindgen_test]
    async fn kanji_slide_shows_static_glyph_beside_animation() {
        // Arrange
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Kanji)));
        ctx.slides.set(vec![AcquaintanceSlideData::Kanji {
            card_id,
            kanji: "明".to_string(),
            name: "свет".to_string(),
            radicals: None,
            example_words: None,
            on_readings: None,
            kun_readings: None,
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert
        let static_glyph = wrapper
            .query_selector("[data-testid=\"acquaintance-kanji-static\"]")
            .unwrap()
            .expect("статичный знак отрендерен на слайде");
        assert_eq!(
            static_glyph.text_content().unwrap(),
            "明",
            "статичный знак — тот же кандзи"
        );
        let animation = wrapper
            .query_selector("[data-testid=\"acquaintance-kanji-animation\"]")
            .unwrap()
            .expect("анимация черт отрендерена на слайде");
        let static_parent = static_glyph.parent_element();
        let animation_parent = animation.parent_element();
        assert!(
            static_parent.is_some_and(|p| animation_parent.is_some_and(|a| p == a)),
            "статичный знак и анимация — сиблинги одного flex-контейнера"
        );
    }

    #[wasm_bindgen_test]
    async fn card_type_tag_follows_current_slide_type() {
        // Arrange: два слайда — слово, затем кандзи
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let word_id = Ulid::new();
        let kanji_id = Ulid::new();
        ctx.state.update(|state| {
            state.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![
                    (word_id, origa::domain::CardType::Vocabulary),
                    (kanji_id, origa::domain::CardType::Kanji),
                ])
                .unwrap(),
            );
        });
        ctx.slides.set(vec![
            AcquaintanceSlideData::Vocabulary {
                card_id: word_id,
                word: "ねこ".to_string(),
                pos_label: None,
                translations: vec!["кошка".to_string()],
            },
            AcquaintanceSlideData::Kanji {
                card_id: kanji_id,
                kanji: "明".to_string(),
                name: "свет".to_string(),
                radicals: None,
                example_words: None,
                on_readings: None,
                kun_readings: None,
            },
        ]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: тег типа показывает тип текущего слайда
        let tag = || {
            wrapper
                .query_selector("[data-testid=\"acquaintance-card-type-tag\"]")
                .unwrap()
                .unwrap()
                .text_content()
                .unwrap()
        };
        let word_tag = tag();
        assert!(
            word_tag.contains("Слово") || word_tag.contains("Word"),
            "тег типа первого слайда — слово, got: {word_tag}"
        );

        ctx.state.update(|state| state.slide_index = 1);
        tick().await;
        let kanji_tag = tag();
        assert!(
            kanji_tag.contains("Кандзи") || kanji_tag.contains("Kanji"),
            "тег типа второго слайда — кандзи, got: {kanji_tag}"
        );
    }

    #[wasm_bindgen_test]
    async fn grammar_slide_renders_explanation_as_markdown() {
        // Arrange: explanation с markdown-разметкой
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Grammar)));
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "ぜひ".to_string(),
            short_description: "наречие".to_string(),
            how_to_form: String::new(),
            examples: String::new(),
            explanation: "**сильное** желание".to_string(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: markdown рендерится, сырая разметка не показывается
        let block = wrapper
            .query_selector("[data-testid=\"acquaintance-grammar-explanation\"]")
            .unwrap()
            .unwrap_or_else(|| panic!("acquaintance-grammar-explanation блок отрендерен"));
        let html = block.inner_html();
        assert!(
            html.contains("<strong>"),
            "объяснение: жирный текст отрендерен, got: {html}"
        );
        assert!(
            !html.contains("**"),
            "объяснение: сырая markdown-разметка скрыта, got: {html}"
        );
    }

    #[wasm_bindgen_test]
    async fn grammar_slide_renders_nuances_as_structured_list() {
        // Arrange: структурные нюансы (schema v2) — пара wrong/correct и
        // свободные notes. Юзер-репорт: прежняя склейка через '; '
        // превращала 5 notes в один абзац с '.;'-разделителями.
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Grammar)));
        let mistake = serde_json::from_str::<origa::dictionary::grammar::CommonMistake>(
            r#"{"wrong": "重いさ", "correct": "重さ"}"#,
        )
        .unwrap();
        let note_one = serde_json::from_str::<origa::dictionary::grammar::NuanceNote>(
            r#"{"tag": "variation", "text": "～さ образует существительное"}"#,
        )
        .unwrap();
        let note_two = serde_json::from_str::<origa::dictionary::grammar::NuanceNote>(
            r#"{"tag": "other", "text": "Качество можно измерять"}"#,
        )
        .unwrap();
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～さ".to_string(),
            short_description: "суффикс степени".to_string(),
            how_to_form: String::new(),
            examples: String::new(),
            explanation: String::new(),
            common_mistakes: vec![mistake],
            notes: vec![note_one, note_two],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: нюансы рендерятся структурой, не склейкой в строку
        let nuances = wrapper
            .query_selector("[data-testid=\"acquaintance-grammar-nuances\"]")
            .unwrap()
            .unwrap_or_else(|| panic!("acquaintance-grammar-nuances блок отрендерен"));
        let text = nuances.text_content().unwrap();
        // Fragments must survive the loaded furigana dictionary: FuriganaText
        // wraps kanji in ruby, so 重いさ reads back as 重い(オモイ)さ in CI —
        // assert only substrings that ruby cannot split.
        for fragment in [
            "重い",
            "重さ",
            " образует существительное",
            "Качество можно измерять",
        ] {
            assert!(
                text.contains(fragment),
                "фрагмент «{fragment}» присутствует, got: {text}"
            );
        }
        assert!(
            !text.contains("; "),
            "склейка '; ' не используется, got: {text}"
        );
        // Пара wrong → correct рендерится со стрелкой
        let html = nuances.inner_html();
        assert!(
            html.contains("grammar-nuance-arrow"),
            "стрелка wrong→correct отрендерена, got: {html}"
        );
        // Каждая note — отдельный элемент списка
        let note_items = nuances
            .query_selector_all(".grammar-nuance-note-item")
            .unwrap();
        assert_eq!(
            note_items.length(),
            2,
            "каждая note — отдельный <li>, got: {text}"
        );
    }

    #[wasm_bindgen_test]
    async fn grammar_slide_hides_nuances_block_when_no_nuances() {
        // Arrange: оба списка нюансов пусты
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Grammar)));
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "Базовый паттерн".to_string(),
            how_to_form: String::new(),
            examples: String::new(),
            explanation: String::new(),
            common_mistakes: Vec::new(),
            notes: Vec::new(),
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: блок нюансов не смонтирован — пустой контейнер с
        // классом .grammar-nuances не должен попадать в DOM
        assert!(
            wrapper
                .query_selector("[data-testid=\"acquaintance-grammar-nuances\"]")
                .unwrap()
                .is_none(),
            "пустые нюансы не рендерят блок"
        );
    }

    // Порядок контент-блоков грам-слайда: определение
    // (explanation) идёт сразу за коротким описанием — ДО таблиц
    // образования и примеров (юзер-репорт: «тяжело понять, что это
    // вообще такое»).
    #[wasm_bindgen_test]
    async fn grammar_slide_places_explanation_before_how_to_form_and_examples() {
        // Arrange: все блоки непустые
        let ctx = acq_context(AcquaintanceStage::Presentation);
        let card_id = Ulid::new();
        ctx.state
            .update(|state| state.hand = Some(hand_of(card_id, origa::domain::CardType::Grammar)));
        ctx.slides.set(vec![AcquaintanceSlideData::Grammar {
            card_id,
            rule_id: Ulid::new(),
            pattern: "～は～です".to_string(),
            short_description: "Базовый паттерн".to_string(),
            how_to_form: "| Элемент |".to_string(),
            examples: "```\n私は学生です。\n```".to_string(),
            explanation: "Фундаментальная конструкция".to_string(),
            common_mistakes: Vec::new(),
            notes: vec![
                serde_json::from_str::<origa::dictionary::grammar::NuanceNote>(
                    r#"{"tag": "other", "text": "нюанс"}"#,
                )
                .unwrap(),
            ],
        }]);

        // Act
        let wrapper = create_wrapper();
        let c2 = ctx.clone();
        mount_with_i18n(&wrapper, move || {
            provide_context(c2.clone());
            view! { <div><AcquaintanceHeaderStrip /><AcquaintanceView /></div> }.into_any()
        });
        tick().await;

        // Assert: порядок блоков в DOM
        let html = wrapper.inner_html();
        let position = |marker: &str| {
            html.find(marker)
                .unwrap_or_else(|| panic!("{marker} должен присутствовать в DOM"))
        };
        let explanation = position("acquaintance-grammar-explanation");
        let how_to_form = position("acquaintance-grammar-how-to-form");
        let examples = position("acquaintance-grammar-examples");
        let nuances = position("acquaintance-grammar-nuances");
        assert!(
            explanation < how_to_form && explanation < examples,
            "explanation идёт раньше how_to_form и examples; got: \
             explanation={explanation}, how_to_form={how_to_form}, examples={examples}"
        );
        assert!(
            how_to_form < examples && examples < nuances,
            "остальной порядок не менялся: how_to_form < examples < nuances; got: \
             how_to_form={how_to_form}, examples={examples}, nuances={nuances}"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
#[wasm_bindgen_test]
async fn audio_recall_play_button_is_square_with_play_icon() {
    // uwuwu#2647 slice 7: центральная аудио-кнопка урока квадратная
    // (без rounded-full) и несёт LuPlay, не LuVolume2.
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <div>
                <AudioRecallCardView
                    card=vocab_card_fixture("温度")
                    show_result=Signal::from(false)
                    on_answer=Callback::new(|_: bool| {})
                    on_reveal=Callback::new(|()| {})
                    on_replay=Callback::new(|()| {})
                    native_language=origa::domain::NativeLanguage::Russian
                    known_kanji=Signal::derive(HashSet::new)
                />
                <div data-testid="ref-lu-play">
                    <Icon icon=icondata::LuPlay width="1.5em" height="1.5em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"audio-recall-play-btn\"]")
        .unwrap()
        .unwrap();
    let class = btn.get_attribute("class").unwrap_or_default();
    assert!(
        !class.contains("rounded-full"),
        "audio button must be square; got: {class}"
    );
    let btn_svg = btn.query_selector("svg").unwrap().unwrap();
    let reference = wrapper
        .query_selector("[data-testid=\"ref-lu-play\"]")
        .unwrap()
        .unwrap();
    let ref_svg = reference.query_selector("svg").unwrap().unwrap();
    assert_eq!(
        btn_svg.inner_html(),
        ref_svg.inner_html(),
        "audio button icon must be LuPlay",
    );

    // BDD frame: Tailwind-утилиты в wasm-окружении не вычисляются
    // (bare HTML без собранного CSS), рамка пинится классом — #2647.
    assert!(
        class.split_whitespace().any(|c| c == "border"),
        "audio button must carry the 1px border width class; got: {class}"
    );
    assert!(
        class.contains("border-[var(--border-dark)]"),
        "audio button must carry the 1px border-dark frame class; got: {class}"
    );

    // #2647 slice 5: теги строки (тип карточки + «АУДИО») — один
    // светлый Default-уровень, ни Filled, ни цветных вариантов.
    // Ряд тегов рендерится НАД карточкой (shell), не внутри неё —
    // выборка от wrapper: в этом монте карточка одна.
    let tags_row_tags = wrapper.query_selector_all(".lesson-tags-row .tag").unwrap();
    assert!(
        tags_row_tags.length() >= 2,
        "tags row must render both tags"
    );
    for i in 0..tags_row_tags.length() {
        let tag = tags_row_tags
            .get(i)
            .unwrap()
            .dyn_into::<web_sys::Element>()
            .unwrap();
        let class = tag.get_attribute("class").unwrap_or_default();
        for colored in ["tag-filled", "tag-olive", "tag-terracotta", "tag-sage"] {
            assert!(
                !class.contains(colored),
                "lesson tag must be Default level; got class: {class}"
            );
        }
    }
}

// AudioRecallCardView
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn audio_recall_front_hides_word_and_shows_reveal_button() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <AudioRecallCardView
                card=vocab_card_fixture("温度")
                show_result=Signal::from(false)
                on_answer=Callback::new(|_: bool| {})
                on_reveal=Callback::new(|()| {})
                on_replay=Callback::new(|()| {})
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-card-root\"]")
            .unwrap()
            .is_some(),
        "audio recall card root must render"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-play-btn\"]")
            .unwrap()
            .is_some(),
        "replay button must render on the question side"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-reveal-btn\"]")
            .unwrap()
            .is_some(),
        "the reveal («Показать») button must render on the question side"
    );
    // The compact header replay belongs to the ANSWER side only — the
    // question side keeps the single big play button.
    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-header-play-btn\"]")
            .unwrap()
            .is_none(),
        "the tags-row replay must NOT render on the question side"
    );
    // Self-assessment lives on the ANSWER side — the rating buttons must
    // NOT be on the question side.
    for test_id in ["audio-recall-know-btn", "audio-recall-dont-know-btn"] {
        assert!(
            wrapper
                .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                .unwrap()
                .is_none(),
            "{test_id} must NOT render before the reveal"
        );
    }
    // The word itself must NOT leak to the question side — audio-only recall
    let page = wrapper.text_content().unwrap();
    assert!(
        !page.contains("温度"),
        "the word must be hidden on the audio-recall question side; got: {page}"
    );
}

#[wasm_bindgen_test]
async fn audio_recall_revealed_answer_shows_word_and_rating_buttons() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <AudioRecallCardView
                card=vocab_card_fixture("温度")
                show_result=Signal::from(true)
                on_answer=Callback::new(|_: bool| {})
                on_reveal=Callback::new(|()| {})
                on_replay=Callback::new(|()| {})
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let page = wrapper.text_content().unwrap();
    assert!(
        page.contains("温度"),
        "the word must render on the answer side; got: {page}"
    );
    // The self-assessment buttons live on the answer side and rate
    // immediately — there is no separate advance step to wait for.
    for test_id in ["audio-recall-know-btn", "audio-recall-dont-know-btn"] {
        assert!(
            wrapper
                .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                .unwrap()
                .is_some(),
            "{test_id} must render on the revealed answer side"
        );
    }
    // The big play button gives way to the compact tags-row replay on the
    // answer side.
    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-play-btn\"]")
            .unwrap()
            .is_none(),
        "the big play button must NOT render on the answer side"
    );
    let header_replay = wrapper
        .query_selector("[data-testid=\"audio-recall-header-play-btn\"]")
        .unwrap()
        .expect("the answer-side replay must render");
    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-header-play-btn\"]")
            .unwrap()
            .is_some(),
        "the tags-row replay must render on the answer side"
    );
    // #2647 slice 9: the compact answer-side replay sits INSIDE the card
    // top-right (shell header_audio slot), not in the tags row above it.
    let card = wrapper
        .query_selector("[data-testid=\"audio-recall-card-root\"]")
        .unwrap()
        .expect("audio recall card root must render");
    assert!(
        card.contains(Some(header_replay.unchecked_ref::<web_sys::Node>())),
        "the answer-side replay must live INSIDE the card's top-right slot"
    );
    let tags_row = wrapper
        .query_selector(".lesson-tags-row")
        .unwrap()
        .expect("tags row must render above the card");
    assert!(
        tags_row
            .query_selector("[data-testid=\"audio-recall-header-play-btn\"]")
            .unwrap()
            .is_none(),
        "the replay button must not render inside the tags row"
    );
}

/// ADR-029: the action row is a sibling of the card, never a child of
/// its vertically centered body. A self-assessment row inside the card
/// hangs in the middle and leaves empty paper below it (uwuwu#1939).
#[wasm_bindgen_test]
async fn audio_recall_answer_actions_are_siblings_of_the_card() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <AudioRecallCardView
                card=vocab_card_fixture("温度")
                show_result=Signal::from(true)
                on_answer=Callback::new(|_: bool| {})
                on_reveal=Callback::new(|()| {})
                on_replay=Callback::new(|()| {})
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"audio-recall-card-root\"]")
        .unwrap()
        .expect("audio recall card root must render");
    for test_id in ["audio-recall-know-btn", "audio-recall-dont-know-btn"] {
        let selector = format!("[data-testid=\"{test_id}\"]");
        assert!(
            wrapper.query_selector(&selector).unwrap().is_some(),
            "{test_id} must remain on the answer side"
        );
        assert!(
            card.query_selector(&selector).unwrap().is_none(),
            "{test_id} must be a sibling of the card, not its child"
        );
    }
}

#[wasm_bindgen_test]
async fn audio_recall_enter_hint_is_keyboard_only_affordance() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <AudioRecallCardView
                card=vocab_card_fixture("温度")
                show_result=Signal::from(false)
                on_answer=Callback::new(|_: bool| {})
                on_reveal=Callback::new(|()| {})
                on_replay=Callback::new(|()| {})
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    // The [Enter] replay hint must be a keyboard-only affordance: wrapped
    // in .kbd-hint it disappears on touch-primary devices (pointer:
    // coarse), exactly like the [1]/[2] hints on the rating buttons. The
    // wasm runner is a fine-pointer environment, so only the wrapper's
    // presence is asserted. Scoped to the question-side prompt block so a
    // future kbd-hint higher in the tree cannot shadow the assertion.
    let hint = wrapper
        .query_selector("[data-testid=\"audio-recall-card-root\"] .kbd-hint")
        .unwrap()
        .and_then(|el| el.text_content())
        .unwrap_or_default();
    assert!(
        hint.trim() == "[Enter]",
        "the enter replay hint must be the kbd-hint element; got: {hint:?}"
    );
}

#[wasm_bindgen_test]
async fn audio_recall_answer_side_keeps_rating_buttons_and_has_no_next_step() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <AudioRecallCardView
                card=vocab_card_fixture("温度")
                show_result=Signal::from(true)
                on_answer=Callback::new(|_: bool| {})
                on_reveal=Callback::new(|()| {})
                on_replay=Callback::new(|()| {})
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    // ADR-050: the self-assessment rates and advances immediately — the
    // «Далее» step must not exist on this card type.
    assert!(
        wrapper
            .query_selector("[data-testid=\"lesson-card-next-btn\"]")
            .unwrap()
            .is_none(),
        "the next-card button must never render on the audio-recall card"
    );
    for test_id in ["audio-recall-know-btn", "audio-recall-dont-know-btn"] {
        assert!(
            wrapper
                .query_selector(&format!("[data-testid=\"{test_id}\"]"))
                .unwrap()
                .is_some(),
            "{test_id} must stay on the answer side — no post-answer swap"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// LessonCardContainer AudioRecall routing (degradation is render-safe)
// ═══════════════════════════════════════════════════════════════════════

/// Disposable i18n mount for components that install GLOBAL listeners
/// (LessonCardContainer registers a document keydown handler): the leaked
/// variant (`mount_with_i18n`) would keep the handler alive for every
/// LATER test on the same page and eventually corrupt the runner. The
/// returned handle unmounts the component (and disposes its reactive
/// owner, removing the listener) when dropped — keep it alive for the
/// test body via `let _mount = …`.
fn mount_container_disposable<F>(
    wrapper: &web_sys::Element,
    f: F,
) -> leptos::mount::UnmountHandle<leptos::tachys::view::any_view::AnyViewState>
where
    F: FnOnce() -> AnyView + 'static,
{
    crate::test_support::mount_disposable(wrapper, move || {
        provide_i18n();
        f()
    })
}

fn lesson_state_with_audio_recall_card() -> RwSignal<crate::pages::lesson::lesson_state::LessonState>
{
    use crate::pages::lesson::lesson_state::LessonState;
    use origa::domain::{LessonCard, LessonCardView};
    use std::collections::HashMap;
    use ulid::Ulid;

    let slot_id = Ulid::new();
    let lesson_card = LessonCard::new(
        slot_id,
        LessonCardView::AudioRecall(vocab_card_fixture("温度")),
        false,
    );
    let mut cards = HashMap::new();
    cards.insert(slot_id, lesson_card);
    RwSignal::new(LessonState {
        card_ids: vec![slot_id],
        cards,
        ..LessonState::default()
    })
}

fn lesson_context_with_audio_mode(
    lesson_state: RwSignal<crate::pages::lesson::lesson_state::LessonState>,
    audio_mode_active: bool,
) -> crate::pages::lesson::LessonContext {
    crate::pages::lesson::LessonContext {
        repository: crate::repository::HybridUserRepository::new(),
        lesson_state,
        is_completed: RwSignal::new(false),
        reload_trigger: RwSignal::new(0),
        is_muted: RwSignal::new(false),
        known_kanji: RwSignal::new(HashSet::new()),
        native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
        audio_mode_active: Memo::new(move |_| audio_mode_active),
    }
}

#[wasm_bindgen_test]
async fn container_renders_audio_front_when_mode_active() {
    let wrapper = create_wrapper();
    let lesson_state = lesson_state_with_audio_recall_card();
    let ctx = lesson_context_with_audio_mode(lesson_state, true);
    let _mount = mount_container_disposable(&wrapper, move || {
        provide_context(ctx.clone());
        provide_context(StoredValue::new(()));
        view! { <super::lesson_card_container::LessonCardContainer /> }.into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-card-root\"]")
            .unwrap()
            .is_some(),
        "live AudioRecall card must render the audio front"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-play-btn\"]")
            .unwrap()
            .is_some(),
        "replay button must be reachable"
    );
}

#[wasm_bindgen_test]
async fn container_degrades_audio_recall_to_normal_when_mode_inactive() {
    let wrapper = create_wrapper();
    let lesson_state = lesson_state_with_audio_recall_card();
    let ctx = lesson_context_with_audio_mode(lesson_state, false);
    let _mount = mount_container_disposable(&wrapper, move || {
        provide_context(ctx.clone());
        provide_context(StoredValue::new(()));
        view! { <super::lesson_card_container::LessonCardContainer /> }.into_any()
    });
    tick().await;

    // Degraded AudioRecall renders through the Normal path (renderer maps
    // the variant unconditionally) — never an empty slot.
    assert!(
        wrapper
            .query_selector("[data-testid=\"lesson-card-root\"]")
            .unwrap()
            .is_some(),
        "degraded AudioRecall must render the Normal card, not an empty slot"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"audio-recall-card-root\"]")
            .unwrap()
            .is_none(),
        "audio front must NOT render when the mode is inactive"
    );
    // The Normal rendering shows the word itself (text front).
    let page = wrapper.text_content().unwrap();
    assert!(
        page.contains("温度"),
        "degraded AudioRecall must show the word as a Normal card; got: {page}"
    );
}

fn lesson_state_with_phrase_listen_card()
-> RwSignal<crate::pages::lesson::lesson_state::LessonState> {
    use crate::pages::lesson::lesson_state::LessonState;
    use origa::domain::{Card, LessonCard, LessonCardView, PhraseCard};
    use std::collections::HashMap;
    use ulid::Ulid;

    let slot_id = Ulid::new();
    let lesson_card = LessonCard::new(
        slot_id,
        LessonCardView::PhraseListen {
            card: Card::Phrase(PhraseCard::new(Ulid::new())),
            audio_file: "none.opus".to_string(),
            options: vec![origa::domain::QuizOption::new(
                "phropt1".to_string(),
                true,
                None,
            )],
        },
        false,
    );
    let mut cards = HashMap::new();
    cards.insert(slot_id, lesson_card);
    RwSignal::new(LessonState {
        card_ids: vec![slot_id],
        cards,
        ..LessonState::default()
    })
}

/// Muted lesson: the phrase audio quiz must degrade to the normal phrase
/// card instead of showing an unanswerable audio player (owner request).
#[wasm_bindgen_test]
async fn container_degrades_phrase_listen_to_normal_when_mode_inactive() {
    let wrapper = create_wrapper();
    let lesson_state = lesson_state_with_phrase_listen_card();
    let ctx = lesson_context_with_audio_mode(lesson_state, false);
    let _mount = mount_container_disposable(&wrapper, move || {
        provide_context(ctx.clone());
        provide_context(StoredValue::new(()));
        view! { <super::lesson_card_container::LessonCardContainer /> }.into_any()
    });
    tick().await;

    // The degraded phrase renders through the Normal path — the card slot
    // is never empty, and neither the audio player nor the quiz options
    // of the listen-quiz branch appear.
    assert!(
        wrapper
            .query_selector("[data-testid=\"lesson-card-root\"]")
            .unwrap()
            .is_some(),
        "muted PhraseListen must render the Normal phrase card, not an empty slot"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"phrase-audio-player\"]")
            .unwrap()
            .is_none(),
        "audio player must NOT render for a muted phrase listen card"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"quiz-option-0\"]")
            .unwrap()
            .is_none(),
        "quiz options must NOT render for a muted phrase listen card"
    );
}

// Freeze semantics (mode sampled once per showing): flipping the mute or
// the pitch-loader signal must NOT recompute the mode of the CURRENT card —
// only advancing to another showing resamples. Guards the lesson rating
// state machine against mid-card mode flips (double rating / stuck card).
#[wasm_bindgen_test]
async fn audio_mode_freezes_for_current_showing_and_resamples_on_advance() {
    use crate::pages::lesson::lesson_state::LessonState;
    use origa::domain::{LessonCard, LessonCardView};
    use std::collections::HashMap;
    use ulid::Ulid;

    let audio_slot = Ulid::new();
    let normal_slot = Ulid::new();
    let mut cards = HashMap::new();
    cards.insert(
        audio_slot,
        LessonCard::new(
            audio_slot,
            LessonCardView::AudioRecall(vocab_card_fixture("温度")),
            false,
        ),
    );
    cards.insert(
        normal_slot,
        LessonCard::new(
            normal_slot,
            LessonCardView::Normal(vocab_card_fixture("猫")),
            false,
        ),
    );
    let lesson_state = RwSignal::new(LessonState {
        card_ids: vec![audio_slot, normal_slot],
        cards,
        ..LessonState::default()
    });
    let reload_trigger = RwSignal::new(0u32);
    let is_muted = RwSignal::new(false);
    let pitch_ready = RwSignal::new(true);
    let native_language = RwSignal::new(origa::domain::NativeLanguage::Russian);

    let audio_mode = super::lesson_state::create_audio_mode_active(
        lesson_state,
        reload_trigger,
        is_muted,
        pitch_ready,
        native_language,
    );

    // Arrange: the browser test runtime has speechSynthesis, so the word is
    // voiceable and the first sample is live.
    assert!(
        audio_mode.get_untracked(),
        "fixture: audio card with TTS available must sample active"
    );

    // Act: mute flips mid-card — the mode must NOT flip with it.
    is_muted.set(true);
    assert!(
        audio_mode.get_untracked(),
        "muting after the showing must not degrade the live card"
    );

    // Advance to another showing: the sample now sees the mute.
    lesson_state.update(|state| state.current_index = 1);
    assert!(
        !audio_mode.get_untracked(),
        "the next card must be sampled with the new mute state"
    );

    // Unmute and come back to the audio card: resampled as live again.
    is_muted.set(false);
    lesson_state.update(|state| state.current_index = 0);
    assert!(
        audio_mode.get_untracked(),
        "returning to the audio card after unmute must resample it as live"
    );
}

/// PhraseListen samples the same per-showing freeze contract: the quiz is
/// live while unmuted, degrades when the NEXT showing is already muted,
/// and a mid-card mute flip never changes the mode of the live card.
#[wasm_bindgen_test]
async fn phrase_listen_mode_degrades_when_muted_and_freezes_for_current_showing() {
    use crate::pages::lesson::lesson_state::LessonState;
    use origa::domain::{Card, LessonCard, LessonCardView, PhraseCard};
    use std::collections::HashMap;
    use ulid::Ulid;

    let phrase_slot = Ulid::new();
    let normal_slot = Ulid::new();
    let mut cards = HashMap::new();
    cards.insert(
        phrase_slot,
        LessonCard::new(
            phrase_slot,
            LessonCardView::PhraseListen {
                card: Card::Phrase(PhraseCard::new(Ulid::new())),
                audio_file: "none.opus".to_string(),
                options: vec![origa::domain::QuizOption::new(
                    "opt".to_string(),
                    true,
                    None,
                )],
            },
            false,
        ),
    );
    cards.insert(
        normal_slot,
        LessonCard::new(
            normal_slot,
            LessonCardView::Normal(vocab_card_fixture("猫")),
            false,
        ),
    );
    let lesson_state = RwSignal::new(LessonState {
        card_ids: vec![phrase_slot, normal_slot],
        cards,
        ..LessonState::default()
    });
    let is_muted = RwSignal::new(false);
    let audio_mode = super::lesson_state::create_audio_mode_active(
        lesson_state,
        RwSignal::new(0u32),
        is_muted,
        RwSignal::new(true),
        RwSignal::new(origa::domain::NativeLanguage::Russian),
    );

    // Unmuted showing: the listen quiz is live.
    assert!(
        audio_mode.get_untracked(),
        "unmuted PhraseListen must sample live"
    );

    // Mid-card mute: the live card keeps its mode until the advance.
    is_muted.set(true);
    assert!(
        audio_mode.get_untracked(),
        "muting after the showing must not degrade the live phrase quiz"
    );

    // The next showing is sampled with the mute: degraded.
    lesson_state.update(|state| state.current_index = 1);
    assert!(
        !audio_mode.get_untracked(),
        "the next card must be sampled with the new mute state"
    );

    // Discriminating case for the PhraseListen mute branch: a FRESH
    // showing of the same phrase quiz under mute must sample degraded —
    // proves the `!is_muted` leg of the predicate, not just the
    // non-phrase-view fallback.
    lesson_state.update(|state| state.current_index = 0);
    assert!(
        !audio_mode.get_untracked(),
        "a resampled phrase quiz under mute must degrade to the normal card"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// LessonCardContainer: disposed-signal regression across all Show branches
// ═══════════════════════════════════════════════════════════════════════

fn quiz_card_fixture(mode: origa::domain::QuizMode, option_text: &str) -> origa::domain::QuizCard {
    origa::domain::QuizCard::new(
        vocab_card_fixture("quizword"),
        vec![origa::domain::QuizOption::new(
            option_text.to_string(),
            true,
            None,
        )],
        mode,
    )
}

/// How the test drives a branch through the production rating pipeline:
/// `Rate` — keyboard "1" after the reveal dispatches `on_rate` (the async
/// spawn_local persist → advance path from Sentry RUST-5); `Next` —
/// keyboard "1" selects an option (synchronously sets
/// `waiting_for_next`/`pending_rating`), then the visible «Далее» button
/// runs `on_next_card` → `on_rate`; `MultiNext` — like `Next` but through
/// the multi-quiz toggle/submit keys.
enum BranchDrive {
    Rate,
    Next,
    MultiNext,
}

/// Eight lesson cards — exactly one per Show branch of
/// `LessonCardContainer` (default, quiz, writing, yesno, phrase_listen,
/// audio_recall, kanji_reading_quiz, grammar_quiz) — paired with a DOM
/// marker that must be present while the card is showing, the stage the
/// marker appears at (question side or answer side) and the drive kind.
fn all_branch_cards(
    writing_marker: &str,
) -> Vec<(origa::domain::LessonCard, String, bool, BranchDrive)> {
    use origa::domain::{Card, LessonCardView, PhraseCard, QuizMode};
    use ulid::Ulid;

    let normal = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::Normal(vocab_card_fixture("normword")),
        false,
    );
    let quiz = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::Quiz(quiz_card_fixture(QuizMode::Single, "quizopt1")),
        false,
    );
    let writing = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::Writing(vocab_card_fixture("writeword")),
        false,
    );
    let yesno = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::YesNo(origa::domain::YesNoCard::new(
            vocab_card_fixture("yesword"),
            "yesword".to_string(),
            "yesnostmt".to_string(),
            true,
        )),
        false,
    );
    let phrase_listen = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::PhraseListen {
            card: Card::Phrase(PhraseCard::new(Ulid::new())),
            audio_file: "phrases/audio/none.opus".to_string(),
            options: vec![origa::domain::QuizOption::new(
                "phropt1".to_string(),
                true,
                None,
            )],
        },
        false,
    );
    let audio_recall = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::AudioRecall(vocab_card_fixture("audioword")),
        false,
    );
    let kanji_reading = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::KanjiReadingQuiz(quiz_card_fixture(QuizMode::Multi, "krqopt1")),
        false,
    );
    let grammar_quiz = origa::domain::LessonCard::new(
        Ulid::new(),
        LessonCardView::GrammarQuiz(origa::domain::GrammarQuizCard::new(
            vocab_card_fixture("gqword"),
            origa::domain::GrammarInfo::new(None, "gqtitle".to_string(), String::new()),
            "grambase".to_string(),
            quiz_card_fixture(QuizMode::Single, "gqopt1"),
        )),
        false,
    );

    // (card, DOM marker, marker_on_answer_side_only, drive)
    vec![
        (normal, "normword".to_string(), false, BranchDrive::Rate),
        (quiz, "quizopt1".to_string(), false, BranchDrive::Next),
        // WritingCard renders a localized "kanji only" fallback for a
        // vocabulary card (kanji fixtures need the CDN kradfile), which
        // still proves the writing branch rendered.
        (
            writing,
            writing_marker.to_string(),
            false,
            BranchDrive::Rate,
        ),
        (yesno, "yesnostmt".to_string(), false, BranchDrive::Next),
        (
            phrase_listen,
            "phropt1".to_string(),
            false,
            BranchDrive::Next,
        ),
        // AudioRecall hides the word on the question side by design — the
        // marker only exists after the reveal.
        (
            audio_recall,
            "audioword".to_string(),
            true,
            BranchDrive::Rate,
        ),
        (
            kanji_reading,
            "krqopt1".to_string(),
            false,
            BranchDrive::MultiNext,
        ),
        (grammar_quiz, "gqopt1".to_string(), false, BranchDrive::Next),
    ]
}

/// Regression for the "Tried to access a reactive value that has already
/// been disposed" panic cascade (Sentry RUST-5/4/9): every Show branch used
/// to receive per-card `Signal::derive`s that died with the rendered
/// fragment, so an effect scheduled before an advance could read a disposed
/// signal during the swap flush. The container now shares container-scoped
/// projections with the card views; this test mounts the real container and
/// cycles reveal → advance through ALL eight branch types. A failure mode
/// of this test is the panic itself resurfacing in the reactive flush.
#[wasm_bindgen_test]
async fn lesson_container_reveal_advance_cycle_covers_all_card_branches() {
    use ulid::Ulid;

    let (set_writing_marker, get_writing_marker) = shared_cell::<String>();
    let (set_lesson_state, get_lesson_state) =
        shared_cell::<RwSignal<crate::pages::lesson::lesson_state::LessonState>>();
    let (set_is_completed, get_is_completed) = shared_cell::<RwSignal<bool>>();
    let wrapper = create_wrapper();

    let _mount = mount_with_router_and_stores(&wrapper, None, move || {
        let i18n = crate::i18n::use_i18n();
        let writing_marker =
            crate::i18n::td_string!(i18n.get_locale_untracked(), lesson.writing_card_kanji_only)
                .to_string();
        set_writing_marker.set(Some(writing_marker.clone()));

        let cards = all_branch_cards(&writing_marker);
        // The dispose sentinel `content.rs` provides in production: without
        // it every on_* handler (on_rate included) degrades to a no-op.
        provide_context(StoredValue::<()>::new(()));
        let mut state = crate::pages::lesson::lesson_state::LessonState::default();
        let total = cards.len();
        for (card, _, _, _) in &cards {
            let slot = Ulid::new();
            state.cards.insert(slot, card.clone());
            state.card_ids.push(slot);
        }
        state.core_count = total;
        let lesson_state = RwSignal::new(state);

        // A live audio_mode_active so the AudioRecall branch is actually
        // taken (not degraded to the default branch): pitch loader "ready"
        // and browser speechSynthesis availability make the sample true.
        let pitch_ready = RwSignal::new(true);
        let audio_mode_active = crate::pages::lesson::lesson_state::create_audio_mode_active(
            lesson_state,
            RwSignal::new(0),
            RwSignal::new(false),
            pitch_ready,
            RwSignal::new(origa::domain::NativeLanguage::Russian),
        );

        let mut ctx = lesson_context();
        ctx.lesson_state = lesson_state;
        let is_completed = RwSignal::new(false);
        set_is_completed.set(Some(is_completed));
        ctx.is_completed = is_completed;
        ctx.audio_mode_active = audio_mode_active;
        provide_context(ctx);

        set_lesson_state.set(Some(lesson_state));
        view! {
            <crate::pages::lesson::lesson_card_container::LessonCardContainer />
        }
        .into_any()
    });

    let lesson_state = get_lesson_state.get().expect("captured lesson state");
    let is_completed = get_is_completed.get().expect("captured is_completed");
    let writing_marker = get_writing_marker.take().expect("captured writing marker");

    // Dispatch a real keydown on the document: the container's global
    // keyboard handler is the production entry into the rating pipeline.
    fn press_key(key: &str) {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        let event = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("keydown event");
        web_sys::window()
            .expect("window")
            .document()
            .expect("document")
            .dispatch_event(&event)
            .expect("dispatch keydown");
    }

    fn next_button_is_visible(wrapper: &web_sys::Element) -> bool {
        wrapper
            .query_selector("[data-testid=\"lesson-card-next-btn\"]")
            .is_ok_and(|button| button.is_some())
    }

    /// Click the visible «Далее» button (NextCardButton) that the
    /// quiz-family branches surface once `waiting_for_next` is set.
    fn click_next_button(wrapper: &web_sys::Element) {
        let next = wrapper
            .query_selector("[data-testid=\"lesson-card-next-btn\"]")
            .expect("query")
            .expect("next button visible after selection");
        next.unchecked_into::<web_sys::HtmlElement>().click();
    }

    for (index, (_, marker, answer_side_only, drive)) in
        all_branch_cards(&writing_marker).into_iter().enumerate()
    {
        // The advance flush from the previous iteration (and the initial
        // mount) must have rendered the current card without a disposed
        // signal read.
        tick().await;
        if !answer_side_only {
            let shown = wait_until(|| wrapper.inner_html().contains(marker.as_str()), 20, 10).await;
            assert!(shown, "card {index} question side must show {marker}");
        }

        // Drive the branch through the production rating pipeline: the
        // async persist → advance continuation is exactly where the
        // disposed-signal panics clustered in production (Sentry RUST-5).
        match drive {
            BranchDrive::Rate => {
                // Reveal flips the shared showing_answer projection; for
                // AudioRecall the marker only exists on the answer side.
                lesson_state.update(|state| state.showing_answer = true);
                tick().await;
                if answer_side_only {
                    let shown =
                        wait_until(|| wrapper.inner_html().contains(marker.as_str()), 20, 10).await;
                    assert!(shown, "card {index} answer side must show {marker}");
                }
                press_key("1");
            },
            BranchDrive::Next => {
                // "1" selects option 0: synchronously reveals the result
                // side and arms pending_rating/waiting_for_next.
                press_key("1");
                tick().await;
                let armed = wait_until(|| next_button_is_visible(&wrapper), 20, 10).await;
                assert!(armed, "card {index} selection must arm the next button");
                click_next_button(&wrapper);
            },
            BranchDrive::MultiNext => {
                // Multi-quiz: toggle option 0, submit with Enter.
                press_key("1");
                tick().await;
                press_key("Enter");
                tick().await;
                let armed = wait_until(|| next_button_is_visible(&wrapper), 20, 10).await;
                assert!(armed, "card {index} submission must arm the next button");
                click_next_button(&wrapper);
            },
        }

        // The rating continuation runs `advance_lesson_state` from a
        // spawn_local AFTER the repository round-trip — the old fragment
        // dies while its effects are still subscribed to the shared
        // projections. The LAST card flips `is_completed` instead of
        // advancing the index.
        let advanced = wait_until(
            || {
                lesson_state.get_untracked().current_index == index + 1
                    || is_completed.get_untracked()
            },
            100,
            30,
        )
        .await;
        assert!(advanced, "card {index} rating must advance the lesson");
        tick().await;
    }

    // The last rating completed the lesson: the container's fragment is
    // fully disposed — exactly the disposal the regression guards.
    let completed = wait_until(|| is_completed.get_untracked(), 20, 10).await;
    assert!(completed, "the last card rating must complete the lesson");
}

// ═══════════════════════════════════════════════════════════════════════
// «Уже знаю» confirm: dispose-mid-flight regression (disposed-signal fix)
// ═══════════════════════════════════════════════════════════════════════

mod know_confirm_dispose {
    use super::*;
    use crate::i18n::I18nContextProvider;
    use crate::pages::lesson::acquaintance_state::{
        AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage,
    };
    use crate::pages::lesson::acquaintance_view::AcquaintanceView;
    use crate::repository::HybridUserRepository;
    use crate::test_support::{arm_task_panic_detector, assert_no_task_panic, mount_disposable};
    use ulid::Ulid;

    /// Presentation-slide fixture shared by the modal tests.
    fn presentation_slide(card_id: Ulid) -> AcquaintanceSlideData {
        AcquaintanceSlideData::Vocabulary {
            card_id,
            word: "私".to_string(),
            pos_label: None,
            translations: vec!["я".to_string()],
        }
    }

    /// Builds the acquaintance context for a one-card presentation hand.
    /// Must be called INSIDE the mount closure: the signals then belong
    /// to the mounted owner, so dropping the mount handle disposes them
    /// exactly like leaving the lesson page does.
    fn presentation_context(card_id: Ulid, repo: HybridUserRepository) -> AcquaintanceContext {
        let state =
            RwSignal::new(crate::pages::lesson::acquaintance_state::AcquaintanceState::default());
        state.update(|s| {
            s.stage = AcquaintanceStage::Presentation;
            s.hand = Some(
                origa::domain::AcquaintanceHand::new(vec![(
                    card_id,
                    origa::domain::CardType::Vocabulary,
                )])
                .unwrap(),
            );
        });
        AcquaintanceContext {
            repository: repo,
            state,
            slides: RwSignal::new(vec![presentation_slide(card_id)]),
            known_kanji: RwSignal::new(HashSet::new()),
            native_language: RwSignal::new(origa::domain::NativeLanguage::Russian),
            current_card: RwSignal::new(None),
            showing_answer: RwSignal::new(false),
            audio_front: RwSignal::new(false),
            acquaintance_randomizer: test_acquaintance_randomizer(),
            coin_randomizer: test_coin_randomizer(),
        }
    }

    /// Opens the confirm modal from the know button (regression for the
    /// user report "the modal stopped opening").
    #[wasm_bindgen_test]
    async fn know_confirm_modal_opens_on_button_click() {
        let card_id = Ulid::new();
        let wrapper = create_wrapper();
        let handle = mount_disposable(&wrapper, move || {
            provide_context(presentation_context(card_id, HybridUserRepository::new()));
            view! { <I18nContextProvider><AcquaintanceView /></I18nContextProvider> }
        });
        let _ = handle;
        tick().await;

        wrapper
            .query_selector("[data-testid=\"acquaintance-know-btn\"]")
            .unwrap()
            .expect("know btn mounted")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        let modal_open = wrapper
            .query_selector("[data-testid=\"acquaintance-know-confirm\"]")
            .unwrap()
            .is_some();
        assert!(modal_open, "confirm modal must open on know-btn click");
    }

    /// Disposing the page mid-confirm must not panic: the confirm task
    /// used to read disposed signals (state/native_language) after its
    /// awaits. The panic detector fails the test on ANY panic escaping
    /// into a spawned task — that fail-loud behavior is intentional.
    #[wasm_bindgen_test]
    async fn know_confirm_survives_page_disposal_without_panic() {
        arm_task_panic_detector().await;
        let card_id = Ulid::new();
        let wrapper = create_wrapper();
        let handle = mount_disposable(&wrapper, move || {
            provide_context(presentation_context(card_id, HybridUserRepository::new()));
            view! { <I18nContextProvider><AcquaintanceView /></I18nContextProvider> }
        });
        tick().await;

        wrapper
            .query_selector("[data-testid=\"acquaintance-know-btn\"]")
            .unwrap()
            .expect("know btn mounted")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-know-confirm-confirm\"]")
            .unwrap()
            .expect("confirm btn mounted")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();

        // Leave the lesson while the mark-known/replacement task is
        // suspended at its first await.
        drop(handle);

        // Let the spawned task resume through its awaits.
        for _ in 0..50 {
            tick().await;
            gloo_timers::future::TimeoutFuture::new(10).await;
        }

        assert_no_task_panic("know-confirm continuation after page dispose");
    }

    /// Persistence contract: the mark-known commit initiated by the
    /// confirm click lands in the repository even when the page is
    /// disposed immediately after — the confirm task deliberately stays
    /// unscoped for exactly this reason.
    #[wasm_bindgen_test]
    async fn know_confirm_commits_mark_known_despite_page_disposal() {
        use crate::test_support::{install_session_for_user, test_user};
        use origa::domain::{Card, Question, VocabularyCard};
        use origa::traits::UserRepository;

        // Cleanup below calls the repository's remote delete: pin the
        // no-listener invariant so it cannot reach a live backend.
        crate::test_support::require_dead_trailbase().await;
        let repo = HybridUserRepository::new();

        // The session-scoped current-user read (GH #634) resolves the seeded
        // user by the session's canonical id, so leftover users of other
        // tests are invisible to the read — no purge needed.
        let mut user = test_user("knowconfirm");
        let study = user
            .create_card(Card::Vocabulary(VocabularyCard::new_with_pos(
                Question::new("私".to_string()).unwrap(),
                None,
                None,
            )))
            .expect("study card created");
        let card_id = *study.card_id();
        repo.save(&user).await.expect("user seeded");
        let _session = install_session_for_user(&user);
        // The mount closure moves the repo in — keep a clone for the
        // post-dispose repository assertions below.
        let repo_for_asserts = repo.clone();

        let wrapper = create_wrapper();
        let handle = mount_disposable(&wrapper, move || {
            provide_context(presentation_context(card_id, repo.clone()));
            view! { <I18nContextProvider><AcquaintanceView /></I18nContextProvider> }
        });
        tick().await;

        wrapper
            .query_selector("[data-testid=\"acquaintance-know-btn\"]")
            .unwrap()
            .expect("know btn mounted")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;
        wrapper
            .query_selector("[data-testid=\"acquaintance-know-confirm-confirm\"]")
            .unwrap()
            .expect("confirm btn mounted")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        drop(handle);

        // Async poll: the repository read is itself async, so the shared
        // sync wait_until cannot drive it — poll manually with bounded
        // attempts.
        let mut known = false;
        for _ in 0..100 {
            tick().await;
            gloo_timers::future::TimeoutFuture::new(20).await;
            if let Ok(Some(current)) = repo_for_asserts.get_current_user().await {
                if current
                    .knowledge_set()
                    .get_card(card_id)
                    .is_some_and(|card| card.memory().is_known_card())
                {
                    known = true;
                    break;
                }
            }
        }

        // Record-level cleanup BEFORE the assert: the store is shared by the
        // whole suite, so failing early must not leave the seeded knowconfirm
        // record behind (session-scoped reads ignore it, but the garbage
        // still accumulates across runs).
        let _ = repo_for_asserts.delete(user.id()).await;

        assert!(
            known,
            "mark-known must commit although the page was disposed mid-confirm"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Счётный суффикс (issue #415): композитный слот и слайд показа
// ═══════════════════════════════════════════════════════════════════════

fn counter_registry_json() -> String {
    let readings = (1..=10)
        .map(|n| {
            format!(
                "{{\"number\":{n},\"reading\":\"r{n}\",\"irregular\":{}}}",
                n % 3 == 1
            )
        })
        .chain(std::iter::once(
            "{\"number\":0,\"reading\":\"nan\",\"irregular\":false}".to_string(),
        ))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"counters\":[{{\"suffix\":\"本\",\"level\":\"N5\",\"glosses\":{{\"Russian\":\"длинные предметы\",\"English\":\"long objects\",\"Korean\":\"자루\",\"Vietnamese\":\"cây\"}},\"readings\":[{readings}]}}]}}"
    )
}

/// Таблица чтений: строки по возрастанию числа, 何 последней; ring-акцента
/// до highlight нет.
#[wasm_bindgen_test]
async fn counter_readings_table_orders_numbers_what_last() {
    origa::dictionary::counters::init_counters(&counter_registry_json()).unwrap();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        use crate::pages::lesson::counter_readings_table::{
            CounterReadingRow, CounterReadingsTable,
        };
        let rows = vec![
            CounterReadingRow {
                number: 0,
                number_label: "何".into(),
                reading: "nan".into(),
                irregular: false,
            },
            CounterReadingRow {
                number: 2,
                number_label: "2".into(),
                reading: "r2".into(),
                irregular: false,
            },
            CounterReadingRow {
                number: 1,
                number_label: "1".into(),
                reading: "r1".into(),
                irregular: true,
            },
        ];
        view! {
            <CounterReadingsTable
                rows=rows
                suffix="本".to_string()
                test_id=Signal::derive(|| "t".to_string())
            />
        }
        .into_any()
    });
    let node_list = wrapper
        .query_selector_all("[data-testid=\"counter-mutations-row\"]")
        .unwrap();
    let rows: Vec<String> = (0..node_list.length())
        .filter_map(|index| node_list.get(index))
        .map(|el| el.text_content().unwrap_or_default())
        .collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[0].contains('1'), "ascending numbers first: {:?}", rows);
    assert!(rows[2].contains("何"), "何 comes last: {:?}", rows);

    // Акцент требует highlight-сигнал: без него ring-класса нет.
    let first = wrapper
        .query_selector_all("[data-testid=\"counter-mutations-row\"]")
        .unwrap()
        .get(1)
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>();
    assert!(
        !first.class_list().contains("ring-inset"),
        "no accent without a highlight signal"
    );
}

/// Раскрытие «Подробнее» на обычной карточке счётного суффикса (owner
/// request, U0IjxQ8I2d): тоггл свёрнут по умолчанию, клик раскрывает
/// полную таблицу чтений реестра. Зарегистрированный суффикс — тоггл
/// есть; незарегистрированный — раскрытия нет вовсе (контракт
/// rows_for_suffix: пустой резолв не рендерится).
#[wasm_bindgen_test]
async fn counter_answer_details_toggle_reveals_registry_readings() {
    use leptos_icons::Icon;

    origa::dictionary::counters::init_counters(&counter_registry_json()).unwrap();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <div>
                <LessonCardAnswer
                    question_text="本".to_string()
                    answer_text="длинные предметы".to_string()
                    answer_translations=None
                    answer_description=None
                    is_expanded=RwSignal::new(true)
                    needs_collapse=RwSignal::new(false)
                    content_ref=NodeRef::new()
                    on_toggle=Callback::new(|_: ()| {})
                    is_kanji=false
                    is_phrase=false
                    is_reversed=false
                    is_counter=true
                    on_readings=None
                    kun_readings=None
                    radicals=None
                    example_words=None
                    grammar_info=None
                    known_kanji=Signal::from(HashSet::new())
                    native_language=origa::domain::NativeLanguage::Russian
                />
                <div data-testid="ref-details-chevron">
                    <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    // Свёрнуто: тоггл есть, таблицы нет.
    let toggle = wrapper
        .query_selector("[data-testid=\"counter-details-toggle\"]")
        .expect("query ok")
        .expect("the details toggle must render for a registered suffix");
    let details_chevron = toggle
        .query_selector("span[aria-hidden=\"true\"] svg")
        .expect("query ok")
        .expect("the details toggle must render the DisclosureChevron glyph");
    let reference_chevron = wrapper
        .query_selector("[data-testid=\"ref-details-chevron\"] svg")
        .expect("query ok")
        .expect("reference LuChevronDown svg");
    assert_eq!(
        details_chevron.inner_html(),
        reference_chevron.inner_html(),
        "the details toggle must use the LuChevronDown glyph"
    );
    assert_eq!(
        toggle.get_attribute("aria-expanded").as_deref(),
        Some("false"),
        "collapsed details toggle must advertise aria-expanded=false"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"counter-readings-table\"]")
            .expect("query ok")
            .is_none(),
        "the readings table must stay collapsed until the toggle is clicked"
    );

    toggle
        .clone()
        .dyn_into::<web_sys::HtmlElement>()
        .expect("toggle is an element")
        .click();
    tick().await;

    assert_eq!(
        toggle.get_attribute("aria-expanded").as_deref(),
        Some("true"),
        "expanded details toggle must advertise aria-expanded=true"
    );
    let table = wrapper
        .query_selector("[data-testid=\"counter-readings-table\"]")
        .expect("query ok")
        .expect("the readings table must render after the toggle click");
    let rows = table
        .query_selector_all("[data-testid=\"counter-mutations-row\"]")
        .unwrap();
    // Реестр — общий OnceLock всей браузерной сессии: другой тест мог
    // засидить минимальный набор раньше фикстуры (CI гоняет полную
    // сессию). Количество строк сверяем с актуальным состоянием
    // реестра; порядок (возрастание, 何 последней) покрывает соседний
    // тест таблицы.
    let expected = origa::dictionary::counters::get_counter("本")
        .map(|entry| entry.readings().len())
        .unwrap_or_default();
    assert!(expected > 0, "the fixture must have seeded 本");
    assert_eq!(
        rows.length() as usize,
        expected,
        "every registry reading renders"
    );
}

/// Незарегистрированный суффикс: раскрытия нет вовсе — пустая таблица не
/// рендерится, тоггл не показывается (контракт rows_for_suffix).
#[wasm_bindgen_test]
async fn counter_answer_without_registry_entry_hides_details_disclosure() {
    origa::dictionary::counters::init_counters(&counter_registry_json()).unwrap();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <LessonCardAnswer
                question_text="匹".to_string()
                answer_text="мелкие животные".to_string()
                answer_translations=None
                answer_description=None
                is_expanded=RwSignal::new(true)
                needs_collapse=RwSignal::new(false)
                content_ref=NodeRef::new()
                on_toggle=Callback::new(|_: ()| {})
                is_kanji=false
                is_phrase=false
                is_reversed=false
                is_counter=true
                on_readings=None
                kun_readings=None
                radicals=None
                example_words=None
                grammar_info=None
                known_kanji=Signal::from(HashSet::new())
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"counter-details-toggle\"]")
            .expect("query ok")
            .is_none(),
        "an unregistered suffix must not render the details disclosure"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// ExampleRecallCard (#528)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn example_companion_keyboard_contract() {
    use super::keyboard_handler::{KeyboardActions, create_keyboard_handler};
    use ulid::Ulid;

    // #528 v2 companion contract: Space reveals the translation through
    // the shared pipeline; on the ANSWER side 1/2 push the binary
    // self-assessment through on_example_answer (rating-free); the
    // on_rate callback is unreachable for the example view at any point.
    let ctx = lesson_context();
    ctx.is_completed.set(false);
    let rated = RwSignal::new(0u32);
    let shown = RwSignal::new(0u32);
    let answered = RwSignal::new(Vec::<bool>::new());

    let card_id = Ulid::new();
    let example_view = origa::domain::LessonCardView::Example {
        card: vocab_card_fixture("たべる"),
        sentence_id: 0,
        start: -1,
        end: -1,
        premiere: true,
        audio: false,
    };
    ctx.lesson_state.update(|state| {
        state.cards.insert(
            card_id,
            origa::domain::LessonCard::new(card_id, example_view, false),
        );
        state.card_ids = vec![card_id];
    });

    let lesson_state_for_show = ctx.lesson_state;
    let handler = create_keyboard_handler(
        ctx.clone(),
        RwSignal::new(None::<Ulid>),
        ctx.lesson_state,
        KeyboardActions {
            on_rate: Callback::new(move |_| rated.update(|n| *n += 1)),
            on_quiz_select: Callback::new(|_| ()),
            on_yesno_select: Callback::new(|_| ()),
            on_quiz_dont_know: Callback::new(|_| ()),
            on_yesno_dont_know: Callback::new(|_| ()),
            on_quiz_toggle: Callback::new(|_| ()),
            on_quiz_submit: Callback::new(|_| ()),
            on_audio_answer: Callback::new(|_| ()),
            on_replay_audio: Callback::new(|_| ()),
            show_answer: Box::new(move || {
                shown.update(|n| *n += 1);
                lesson_state_for_show.update(|state| state.showing_answer = true);
            }),
            on_next_card: Callback::new(|_| ()),
            on_example_answer: Callback::new(move |understood: bool| {
                answered.update(|v| v.push(understood));
            }),
        },
    );

    let press = |key: &str| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("keydown event");
        handler(ev);
    };

    // Question side: digits stay inert; then Space reveals.
    press("1");
    assert!(
        answered.get_untracked().is_empty(),
        "digits inert before reveal"
    );
    press(" ");
    assert_eq!(shown.get(), 1, "Space reveals the translation");
    assert_eq!(rated.get(), 0, "no FSRS rating so far");

    // Answer side: 1 = didn't understand, 2 = understood; 3/4 inert;
    // on_rate unreachable.
    press("3");
    press("4");
    assert!(answered.get_untracked().is_empty(), "3/4 stay inert");
    press("1");
    press("2");
    assert_eq!(
        answered.get_untracked(),
        vec![false, true],
        "1 → didn't understand, 2 → understood"
    );
    assert_eq!(rated.get(), 0, "the example view never reaches on_rate");

    // Control (the test is not a vacuum): the same keys on a Normal card
    // DO reveal and rate — the special-casing is example-specific.
    let normal = origa::domain::LessonCardView::Normal(vocab_card_fixture("ねこ"));
    ctx.lesson_state.update(|state| {
        state.cards.insert(
            card_id,
            origa::domain::LessonCard::new(card_id, normal, false),
        );
        state.showing_answer = false;
    });
    press(" ");
    assert_eq!(shown.get(), 2, "control: Normal reveals on Space");
    press("1");
    assert_eq!(rated.get(), 1, "control: Normal rates on 1");
}

/// uwuwu#2992: the binary answer BUTTONS must rate the example through
/// `on_example_answer` — «Понял» with `true`, «Не понял» with `false` —
/// exactly like the 1/2 keys do. Before the fix both buttons called the
/// rating-free advance, so no `Card::Example` was ever created from a
/// click/tap: the «Примеры» page stayed empty and the same premiere
/// repeated in later lessons. The answer buttons must NOT advance
/// rating-free themselves — advance is `on_example_answer`'s job after
/// the use case (the load-failed «Далее» fallback keeps `on_advance`).
#[wasm_bindgen_test]
async fn example_recall_buttons_rate_the_example() {
    if crate::loaders::example_loader::load_example_detail(0)
        .await
        .is_err()
    {
        crate::test_support::log_corpus_skip(
            "example recall buttons: CDN corpus snapshot older than code (example detail unavailable)",
        );
        return;
    }

    let answered = RwSignal::new(Vec::<bool>::new());
    let advanced = RwSignal::new(0u32);
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        // Muted lesson context: the announcement Effect must not prefetch
        // the clip into the process-global blob cache (the autoplay test
        // asserts it empty on entry).
        let ctx = lesson_context();
        ctx.is_muted.set(true);
        provide_context(ctx);
        view! {
            <super::example_recall_card::ExampleRecallCard
                sentence_id=0
                known_kanji=Signal::derive(std::collections::HashSet::new)
                show_answer=Signal::from(true)
                on_show_answer=Callback::new(|_| ())
                on_advance=Callback::new(move |_| advanced.update(|n| *n += 1))
                on_example_answer=Callback::new(move |understood: bool| {
                    answered.update(|v| v.push(understood));
                })
            />
        }
        .into_any()
    });
    tick().await;

    let buttons_rendered = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"lesson-example-understood\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(buttons_rendered, "answer-side buttons rendered");

    wrapper
        .query_selector("[data-testid=\"lesson-example-understood\"]")
        .unwrap()
        .expect("understood button")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert_eq!(
        answered.get_untracked(),
        vec![true],
        "«Понял» click rates the example as understood"
    );
    assert_eq!(
        advanced.get(),
        0,
        "the answer buttons must not advance rating-free — advance belongs to on_example_answer after the use case"
    );

    wrapper
        .query_selector("[data-testid=\"lesson-example-not-understood\"]")
        .unwrap()
        .expect("not-understood button")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert_eq!(
        answered.get_untracked(),
        vec![true, false],
        "«Не понял» click rates the example as not understood"
    );
    assert_eq!(
        advanced.get(),
        0,
        "still no rating-free advance from the answer buttons"
    );
}

/// #528 regression: the card announcement must go CDN-first — the
/// generated clip is prefetched (observable via the blob-URL cache),
/// not spoken through platform TTS. The old bug (autoplay = speak_tts_text
/// while the manual button played our clip) leaves the cache empty for
/// the clip path, so `get_cached_blob_url` is the deterministic
/// discriminator: no network flakiness, no speechSynthesis stubs.
#[wasm_bindgen_test]
async fn example_recall_autoplay_announces_with_generated_clip() {
    use crate::repository::cdn_provider::get_cached_blob_url;

    let clip = "examples/audio/000000.opus";
    assert!(
        get_cached_blob_url(clip).is_none(),
        "precondition: clip not cached before mount"
    );

    // The CDN corpus snapshot may lack this example's audio. Without the
    // detail the card cannot render at all, so this is a soft skip (with a
    // visible marker), not a weakened assertion.
    if crate::loaders::example_loader::load_example_detail(0)
        .await
        .is_err()
    {
        crate::test_support::log_corpus_skip(
            "example autoplay: CDN corpus snapshot older than code (examples/audio unavailable)",
        );
        return;
    }
    assert!(
        get_cached_blob_url(clip).is_none(),
        "precondition: clip not cached before mount"
    );

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <super::example_recall_card::ExampleRecallCard
                sentence_id=0
                known_kanji=Signal::derive(std::collections::HashSet::new)
                show_answer=Signal::from(false)
                on_show_answer=Callback::new(|_| ())
                on_advance=Callback::new(|_| ())
                on_example_answer=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    // Gate on the question side rendering: the announcement Effect fires
    // the moment the example detail resolves, so this orders the poll
    // after the spawn instead of racing it.
    let rendered = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"lesson-example-ja\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(rendered, "question side rendered");

    // The announcement prefetched the clip right after render; generous
    // budget for the CI network (S3 round-trip on a shared runner).
    let announced = wait_until(|| get_cached_blob_url(clip).is_some(), 80, 250).await;
    assert!(
        announced,
        "announcement prefetched the generated clip (CDN-first, TTS is only the fallback)"
    );
}

#[wasm_bindgen_test]
async fn example_recall_failed_load_is_not_a_dead_end() {
    // A chunk that does not exist (huge sentence id → missing chunk file)
    // makes the loader fail: the card must render the explicit
    // «unavailable» notice WITH the advance button — the lesson always
    // has a way forward, never a silent dead end.
    let wrapper = create_wrapper();
    let (set_advanced, get_advanced) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let advanced = RwSignal::new(false);
        set_advanced.set(Some(advanced));
        let on_advance = Callback::new(move |_: ()| advanced.set(true));
        view! {
            <super::example_recall_card::ExampleRecallCard
                sentence_id=u32::MAX - 7
                known_kanji=Signal::derive(std::collections::HashSet::new)
                show_answer=Signal::from(false)
                on_show_answer=Callback::new(|_| ())
                on_advance=on_advance
                on_example_answer=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    let notice_shown = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"lesson-example-unavailable\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(
        notice_shown,
        "unavailable notice renders on chunk load failure"
    );

    wrapper
        .query_selector("[data-testid=\"lesson-example-next\"]")
        .unwrap()
        .expect("advance button present alongside the notice")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert!(
        get_advanced.get().expect("captured").get(),
        "advance fires on click — no dead end"
    );
}

/// #822 regression guard, reverted once by the #856 auto-merge: the
/// reveal button must live INSIDE the centered container
/// (`lesson-example-recall`), not as a separate flex child of the Card —
/// a sibling Show pinned the button to the bottom edge and dragged the
/// sentence off-center (owner report: «текст прибивает к краям»).
#[wasm_bindgen_test]
async fn example_reveal_button_lives_inside_centered_group() {
    // The reveal renders only once the example detail loads — the same
    // marked CDN gate as the autoplay test (a stale corpus soft-skips).
    if crate::loaders::example_loader::load_example_detail(0)
        .await
        .is_err()
    {
        crate::test_support::log_corpus_skip(
            "example reveal placement: CDN corpus snapshot older than code (example detail unavailable)",
        );
        return;
    }

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        // Muted lesson context: the announcement Effect must NOT prefetch
        // the clip — the blob-URL cache is process-global and the
        // autoplay test below asserts it empty on entry (test-order
        // isolation). The mute has no bearing on the DOM contract.
        let ctx = lesson_context();
        ctx.is_muted.set(true);
        provide_context(ctx);
        view! {
            <super::example_recall_card::ExampleRecallCard
                sentence_id=0
                known_kanji=Signal::derive(std::collections::HashSet::new)
                show_answer=Signal::from(false)
                on_show_answer=Callback::new(|_| ())
                on_advance=Callback::new(|_| ())
                on_example_answer=Callback::new(|_| ())
            />
        }
        .into_any()
    });
    tick().await;

    let rendered = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"lesson-example-reveal\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(rendered, "reveal button rendered with the loaded example");

    let button = wrapper
        .query_selector("[data-testid=\"lesson-example-reveal\"]")
        .unwrap()
        .expect("reveal button");
    let centered = wrapper
        .query_selector("[data-testid=\"lesson-example-recall\"]")
        .unwrap()
        .expect("centered container");
    assert!(
        centered.contains(Some(button.unchecked_ref::<web_sys::Node>())),
        "the reveal must be a child of the centered group, not a bottom-pinned Card sibling"
    );
}

/// uwuwu#2253: in audio mode the question side's main action is a
/// large central Play button (`data-testid=play`) INSIDE the card —
/// the header button in the tags row is hidden until the answer side.
/// Text mode keeps the old shape: no `play`, header button present.
#[wasm_bindgen_test]
async fn example_audio_play_button_lives_inside_the_card() {
    if crate::loaders::example_loader::load_example_detail(0)
        .await
        .is_err()
    {
        crate::test_support::log_corpus_skip(
            "example audio play placement: CDN corpus snapshot older than code (example detail unavailable)",
        );
        return;
    }

    let mount_card = |audio: bool, show_answer: RwSignal<bool>| {
        let wrapper = create_wrapper();
        mount_with_i18n(&wrapper, move || {
            let ctx = lesson_context();
            ctx.is_muted.set(true);
            provide_context(ctx);
            view! {
                <super::example_recall_card::ExampleRecallCard
                    sentence_id=0
                    audio=audio
                    known_kanji=Signal::derive(std::collections::HashSet::new)
                    show_answer=Signal::from(show_answer)
                    on_show_answer=Callback::new(|_| ())
                    on_advance=Callback::new(|_| ())
                on_example_answer=Callback::new(|_| ())
                />
            }
            .into_any()
        });
        wrapper
    };

    // Audio mode, question side: `play` inside the card, no header button.
    let show_answer = RwSignal::new(false);
    let wrapper = mount_card(true, show_answer);
    tick().await;
    let played = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"play\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(played, "audio mode must render the central play button");
    let play_btn = wrapper
        .query_selector("[data-testid=\"play\"]")
        .unwrap()
        .expect("play button");
    crate::test_support::inject_app_stylesheet();
    assert_eq!(
        computed_style_prop(&play_btn, "width"),
        "64px",
        "central example play button must be a 64px square (#2647 slice 7)"
    );
    assert_eq!(
        computed_style_prop(&play_btn, "height"),
        "64px",
        "central example play button must be a 64px square (#2647 slice 7)"
    );
    assert_eq!(
        computed_style_prop(&play_btn, "border-top-width"),
        "1px",
        "central example play button must keep the 1px frame (#2647 slice 7)"
    );
    let card = wrapper
        .query_selector("[data-testid=\"lesson-example-recall-card\"]")
        .unwrap()
        .expect("example card");
    assert!(
        card.contains(Some(play_btn.unchecked_ref::<web_sys::Node>())),
        "the play button must live INSIDE the card, not in the tags row"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"lesson-example-audio\"]")
            .unwrap()
            .is_none(),
        "the header button stays hidden on the audio question side"
    );

    // Answer side: the central button goes away, the header button returns.
    show_answer.set(true);
    tick().await;
    let flipped = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"lesson-example-audio\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(flipped, "the header button returns on the answer side");
    assert!(
        wrapper
            .query_selector("[data-testid=\"play\"]")
            .unwrap()
            .is_none(),
        "the central play button unmounts on the answer side"
    );
    // #2647 slice 9: the answer-side header replay sits inside the card.
    let answer_card = wrapper
        .query_selector("[data-testid=\"lesson-example-recall-card\"]")
        .unwrap()
        .expect("example card");
    let answer_header = wrapper
        .query_selector("[data-testid=\"lesson-example-audio\"]")
        .unwrap()
        .expect("answer-side header replay button");
    assert!(
        answer_card.contains(Some(answer_header.unchecked_ref::<web_sys::Node>())),
        "the answer-side header replay must live INSIDE the card"
    );

    // Text mode: no central play at all, header button on the question side.
    let wrapper = mount_card(false, RwSignal::new(false));
    tick().await;
    let rendered = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"lesson-example-ja\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(rendered, "text mode question side rendered");
    assert!(
        wrapper
            .query_selector("[data-testid=\"play\"]")
            .unwrap()
            .is_none(),
        "text mode has no central play button"
    );
    let text_header = wrapper
        .query_selector("[data-testid=\"lesson-example-audio\"]")
        .unwrap()
        .expect("text mode keeps the header audio button");
    let text_card = wrapper
        .query_selector("[data-testid=\"lesson-example-recall-card\"]")
        .unwrap()
        .expect("example card");
    assert!(
        text_card.contains(Some(text_header.unchecked_ref::<web_sys::Node>())),
        "the text-mode header replay must live INSIDE the card too"
    );
}

/// Result-review round for #2253 (slice 1 lesson scenario): clicking
/// Skip on the writing card must take the same transition as
/// completing the drawing — the answer side opens (rating buttons),
/// on_show_answer fires, and Skip itself never rates. The kanji card
/// fixture is deserialized directly (the `KanjiCard::new` kradfile
/// gate is bypassed; readings degrade to None per field).
#[wasm_bindgen_test]
async fn writing_card_skip_button_opens_the_answer_side() {
    let card: origa::domain::Card = serde_json::from_str(r#"{"Kanji":{"kanji":{"text":"食"}}}"#)
        .expect("kanji card fixture deserializes");

    let shown = RwSignal::new(false);
    let rated = RwSignal::new(0u32);
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        view! {
            <super::writing_card::WritingCard
                card=card.clone()
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(std::collections::HashSet::new)
                disabled=Signal::from(false)
                on_rate=Callback::new(move |_: origa::domain::Rating| {
                    rated.update(|n| *n += 1);
                })
                on_show_answer=Callback::new(move |_: ()| shown.set(true))
            />
        }
        .into_any()
    });
    tick().await;

    // The question side mounts the practice with its Skip button
    // (visible in loading and error states alike, so no art seed is
    // needed for this contract).
    let skip_ready = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"writing-practice-skip-btn\"]")
                .unwrap()
                .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(
        skip_ready,
        "the writing card must render its Skip button; DOM: {}",
        wrapper.inner_html()
    );

    wrapper
        .query_selector("[data-testid=\"writing-practice-skip-btn\"]")
        .unwrap()
        .expect("skip button")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;

    let answered = wait_until(
        || {
            shown.get_untracked()
                && wrapper
                    .query_selector("[data-testid=\"lesson-rating-btn-good\"]")
                    .unwrap()
                    .is_some()
        },
        40,
        250,
    )
    .await;
    assert!(
        answered,
        "Skip must open the answer side with the rating buttons; DOM: {}",
        wrapper.inner_html()
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"writing-practice-skip-btn\"]")
            .unwrap()
            .is_none(),
        "the practice (and its Skip) unmounts on the answer side"
    );
    assert_eq!(
        rated.get_untracked(),
        0,
        "Skip never rates by itself — the learner rates after seeing the answer"
    );
}

mod counter_pack_contract {
    use super::*;
    use crate::pages::lesson::counter_bindings_session::CounterBindingsSession;
    use origa::domain::CounterCard;

    /// Регрессия юзер-репорта 0.8.0-rc (канон — док-комментарий prop
    /// on_rate_binding сессии): сессия не продвигает урок сама, оценка
    /// последней связки уходит с is_last=true.
    #[wasm_bindgen_test]
    async fn counter_pack_last_binding_rates_with_is_last_and_freezes() {
        // RwSignal (Send+Sync) — запись из колбэка, чтение в ассертах.
        let calls = RwSignal::new(Vec::<(u8, origa::domain::Rating, bool)>::new());
        let on_rate = Callback::new(move |(n, r, last): (u8, origa::domain::Rating, bool)| {
            calls.update(|c| c.push((n, r, last)));
        });

        let card = origa::domain::Card::Counter(CounterCard::new("本"));
        // Порядок пачки: цифры подряд, 何 (0) — последней.
        let items = vec![
            origa::domain::CounterBindingItem::new(1),
            origa::domain::CounterBindingItem::new(2),
            origa::domain::CounterBindingItem::new(0),
        ];

        let wrapper = create_wrapper();
        let card2 = card.clone();
        let items2 = items.clone();
        let on_rate2 = on_rate;
        mount_with_i18n(&wrapper, move || {
            view! {
                <CounterBindingsSession
                    card=card2
                    items=items2
                    on_rate_binding=on_rate2
                    is_muted=Signal::derive(|| false)
                    test_id=Signal::derive(|| "counter-bindings-card".to_string())
                />
            }
            .into_any()
        });
        tick().await;

        let click = |sel: &str| {
            wrapper
                .query_selector(sel)
                .unwrap()
                .expect(sel)
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
        };

        // Полный проход пачки: reveal + «Знаю» на каждой связке.
        for _ in 0..3 {
            click("[data-testid=\"counter-binding-show-answer-btn\"]");
            tick().await;
            click("[data-testid=\"lesson-rating-btn-good\"]");
            tick().await;
        }

        assert_eq!(
            calls.get(),
            vec![
                (1, origa::domain::Rating::Good, false),
                (2, origa::domain::Rating::Good, false),
                (0, origa::domain::Rating::Good, true),
            ],
            "последняя оценка обязана нести is_last=true — advance урока сериализует контейнер"
        );

        // Замороженный ответ: фронт-кнопок нет, повторные клики молчат.
        assert!(
            wrapper
                .query_selector("[data-testid=\"counter-binding-show-answer-btn\"]")
                .unwrap()
                .is_none()
        );
        assert_eq!(calls.get().len(), 3, "finished-гейт: дублей рейтинга нет");
    }

    /// Юзер-репорт (ответ пачки): чтение — ГЛАВНЫЙ текст ответа, никакой
    /// ruby-фуриганы; вложенной шкалы «k / N» больше нет (прогресс живёт
    /// в общем счётчике хедера); пара «Не знаю / Знаю» — ПОД карточкой
    /// (не потомок Card), кнопка озвучки — в строке тегов над карточкой.
    /// Тоггл «Подробнее/Свернуть» таблицы чтений
    /// (`counter-binding-mutations-toggle`) — Ghost-кнопка с общим
    /// DisclosureChevron (`LuChevronDown`) внутри.
    #[wasm_bindgen_test]
    async fn counter_pack_answer_is_reading_only_with_rating_below_card_and_chevron_toggle() {
        use leptos_icons::Icon;

        // Реестр счётчиков — OnceLock: minimal-инициализация покрывает
        // 本 (1..3 + 何), последующие вызовы молча игнорируются (если
        // другой тест успел загрузить полный реестр — тем лучше).
        origa::dictionary::counters::init_minimal_counters();
        let on_rate = Callback::new(|_: (u8, origa::domain::Rating, bool)| ());
        let card = origa::domain::Card::Counter(CounterCard::new("本"));
        let items = vec![
            origa::domain::CounterBindingItem::new(1),
            origa::domain::CounterBindingItem::new(2),
        ];

        let wrapper = create_wrapper();
        let card2 = card.clone();
        let items2 = items.clone();
        let on_rate2 = on_rate;
        mount_with_i18n(&wrapper, move || {
            view! {
                <div>
                    <CounterBindingsSession
                        card=card2
                        items=items2
                        on_rate_binding=on_rate2
                        is_muted=Signal::derive(|| true)
                        test_id=Signal::derive(|| "counter-bindings-card".to_string())
                    />
                    <div data-testid="ref-counter-binding-chevron">
                        <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                    </div>
                </div>
            }
            .into_any()
        });
        tick().await;

        // Вложенной шкалы нет — до и после раскрытия.
        assert!(
            wrapper
                .query_selector("[data-testid=\"counter-bindings-progress\"]")
                .unwrap()
                .is_none(),
            "the nested pack progress must be gone (the common counter owns it)"
        );

        let click = |sel: &str| {
            wrapper
                .query_selector(sel)
                .unwrap()
                .expect(sel)
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
                .click();
        };
        click("[data-testid=\"counter-binding-show-answer-btn\"]");
        tick().await;

        // #2647 slice 8: the Ghost «Подробнее/Свернуть» toggle carries the
        // shared DisclosureChevron glyph inside the button.
        let mutations_toggle = wrapper
            .query_selector("[data-testid=\"counter-binding-mutations-toggle\"]")
            .unwrap()
            .expect("answer side must render the counter-binding mutations toggle");
        let mutations_glyph = mutations_toggle
            .query_selector("span[aria-hidden=\"true\"] svg")
            .unwrap()
            .expect("counter-binding mutations toggle must render the DisclosureChevron svg");
        let reference_chevron = wrapper
            .query_selector("[data-testid=\"ref-counter-binding-chevron\"] svg")
            .unwrap()
            .expect("reference LuChevronDown svg");
        assert_eq!(
            mutations_glyph.inner_html(),
            reference_chevron.inner_html(),
            "counter-binding mutations toggle must use the LuChevronDown glyph"
        );

        // Ответ — чтение из реестра для первой связки (какой реестр ни
        // зафиксировала OnceLock-гонка соседних тестов — полный из CDN
        // JSON, minimal или латиница фикстуры таблицы — источник один).
        let reading = wrapper
            .query_selector("[data-testid=\"counter-binding-answer-reading\"]")
            .unwrap()
            .expect("reading text on the answer")
            .text_content()
            .unwrap_or_default();
        let trimmed = reading.trim().to_string();
        let expected = origa::dictionary::counters::get_counter("本")
            .and_then(|e| e.reading_for(1))
            .unwrap_or_default()
            .to_string();
        assert!(
            !expected.is_empty(),
            "test registry must carry the 本 first binding"
        );
        assert_eq!(
            trimmed, expected,
            "the answer's main text is the registry reading (1×本)"
        );

        // Никакой фуриганы: ни ruby-подписи, ни furigana-класса.
        let card_el = wrapper
            .query_selector("[data-testid=\"counter-bindings-card\"]")
            .unwrap()
            .expect("pack card");
        assert!(
            wrapper.query_selector("rt").unwrap().is_none()
                && wrapper.query_selector(".furigana-ruby").unwrap().is_none(),
            "the answer side must not carry furigana (owner request)"
        );

        // Пара «Не знаю / Знаю» — ПОД карточкой: кнопки не потомки Card
        // (компоновка эталона RatingButtons, «не по центру карточки»).
        let rate_btn = wrapper
            .query_selector("[data-testid=\"lesson-rating-btn-again\"]")
            .unwrap()
            .expect("rating button rendered on the answer");
        assert!(
            !card_el.contains(Some(rate_btn.unchecked_ref::<web_sys::Node>())),
            "the rating pair must render below the card, not inside it"
        );

        // Кнопка озвучки — в строке тегов НАД карточкой (не в теле ответа):
        // тоже не потомок Card. В мьюте её нет — звук выдал бы ответ.
        assert!(
            wrapper
                .query_selector("[data-testid=\"counter-binding-audio-btn\"]")
                .unwrap()
                .is_none(),
            "muted lesson keeps the replay button hidden"
        );
    }

    /// uwuwu#1038: the shared path resolver must emit the generator's exact
    /// key — a swapped suffix/number/reading here means a silent 404 that
    /// only users without TTS would notice. Pure: independent of the global
    /// registry that earlier suites seed with fixture readings.
    #[wasm_bindgen_test]
    fn counter_binding_path_matches_the_generator_key() {
        use crate::pages::lesson::counter_bindings_session::binding_audio_path;

        assert_eq!(
            binding_audio_path("本", 1, "いっぽん"),
            "counters/audio/0000000000PDGQF71X2WG9STTS.opus"
        );
        assert_ne!(
            binding_audio_path("本", 1, "いっぽん"),
            binding_audio_path("本", 2, "いっぽん"),
            "number is part of the key"
        );
    }

    /// uwuwu#1038: the reveal channel prefetches the recorded clip from the
    /// CDN (blob-URL cache is the deterministic discriminator, like #528).
    /// The global counter registry is fixture-seeded by other suites, so
    /// this drives the same helper the reveal calls with a real clip key.
    #[wasm_bindgen_test]
    async fn counter_binding_clip_is_prefetched_cdn_first() {
        use crate::pages::lesson::counter_bindings_session::{
            binding_audio_path, play_binding_audio,
        };
        use crate::repository::cdn_provider::{cdn, fetch_text_verified, get_cached_blob_url};
        use origa::traits::CdnProvider;

        // A clip no other suite drives (本 × 1 is used by the key pin).
        let clip = binding_audio_path("つ", 5, "いつつ");
        // The CDN corpus snapshot may predate counters/audio/ — a stale
        // corpus, not a broken seed, so this skip stays legal under CI.
        // Mark it visibly instead of a silent warn: fetch_bytes only probes
        // availability, it does not touch the blob-URL cache this test
        // observes.
        if fetch_text_verified("counters/counters.json").await.is_err()
            || cdn().fetch_bytes(&clip).await.is_err()
        {
            crate::test_support::log_corpus_skip(
                "counter clip prefetch: CDN corpus snapshot older than code (counters/audio unavailable)",
            );
            return;
        }
        assert!(
            get_cached_blob_url(&clip).is_none(),
            "precondition: clip not cached before playback"
        );

        play_binding_audio(&clip, "いつつ");

        let announced = wait_until(|| get_cached_blob_url(&clip).is_some(), 80, 250).await;
        assert!(
            announced,
            "the reveal channel prefetched the recorded clip (CDN-first, TTS only degrades)"
        );
    }

    /// uwuwu#1038: a binding number missing from the registry has no
    /// reading, hence no clip and no replay button — a dead button would
    /// 404 and have no TTS text to fall back to.
    #[wasm_bindgen_test]
    async fn counter_pack_orphan_binding_hides_replay_button() {
        let on_rate = Callback::new(|_: (u8, origa::domain::Rating, bool)| ());
        let wrapper = create_wrapper();
        mount_with_i18n(&wrapper, move || {
            view! {
                <CounterBindingsSession
                    card=origa::domain::Card::Counter(CounterCard::new("虚"))
                    items=vec![origa::domain::CounterBindingItem::new(1)]
                    on_rate_binding=on_rate
                    is_muted=Signal::derive(|| false)
                    test_id=Signal::derive(|| "counter-bindings-card".to_string())
                />
            }
            .into_any()
        });
        tick().await;

        wrapper
            .query_selector("[data-testid=\"counter-binding-show-answer-btn\"]")
            .unwrap()
            .expect("reveal button")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        assert!(
            wrapper
                .query_selector("[data-testid=\"counter-binding-audio-btn\"]")
                .unwrap()
                .is_none(),
            "a suffix absent from the registry must not render a dead replay button"
        );
    }

    /// #2647 slice 9: on the revealed answer the counter pack's replay
    /// button lives INSIDE the Card at the top-right corner, not in the
    /// tags row above it (the old home of the button).
    #[wasm_bindgen_test]
    async fn counter_pack_audio_button_lives_inside_card_top_right() {
        origa::dictionary::counters::init_minimal_counters();
        let on_rate = Callback::new(|_: (u8, origa::domain::Rating, bool)| ());
        let wrapper = create_wrapper();
        mount_with_i18n(&wrapper, move || {
            view! {
                <CounterBindingsSession
                    card=origa::domain::Card::Counter(CounterCard::new("本"))
                    items=vec![origa::domain::CounterBindingItem::new(1)]
                    on_rate_binding=on_rate
                    is_muted=Signal::derive(|| false)
                    test_id=Signal::derive(|| "counter-bindings-card".to_string())
                />
            }
            .into_any()
        });
        tick().await;

        wrapper
            .query_selector("[data-testid=\"counter-binding-show-answer-btn\"]")
            .unwrap()
            .expect("reveal button")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        tick().await;

        let card = wrapper
            .query_selector("[data-testid=\"counter-bindings-card\"]")
            .unwrap()
            .expect("pack card");
        let audio_btn = card
            .query_selector("[data-testid=\"counter-binding-audio-btn\"]")
            .unwrap()
            .expect("the revealed answer's replay button must live inside the card");
        let tags_row = wrapper
            .query_selector(".lesson-tags-row")
            .unwrap()
            .expect("tags row renders above the card");
        assert!(
            tags_row
                .query_selector("[data-testid=\"counter-binding-audio-btn\"]")
                .unwrap()
                .is_none(),
            "the replay button must not sit in the tags row"
        );
        let slot = audio_btn
            .parent_element()
            .expect("audio-buttons wrapper")
            .parent_element()
            .expect("absolute slot");
        let slot_class = slot.get_attribute("class").unwrap_or_default();
        assert!(
            slot_class.contains("absolute")
                && slot_class.contains("top-2")
                && slot_class.contains("right-2"),
            "the replay button must sit in the card's top-right slot; got: {slot_class}"
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// #2647 slice 9: header audio inside the card (shell slot) + slice 3
// title reserve in the compact quiz family
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn quiz_card_header_audio_is_inside_card_and_title_reserves_slot() {
    use super::quiz_card::{QuizCardView, QuizVariant};

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <QuizCardView
                quiz_card=multi_quiz_fixture()
                show_result=Signal::from(false)
                selected_option=None
                on_select_option=Callback::new(|_: usize| ())
                on_dont_know=Callback::new(|_: ()| ())
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                quiz_variant=QuizVariant::Reading
                selected_options=Signal::derive(HashSet::new)
                multi_submitted=Signal::from(false)
                multi_result=None
                on_toggle=Callback::new(|_: usize| ())
                on_submit=Callback::new(|_: ()| ())
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"lesson-card-root\"]")
        .unwrap()
        .expect("quiz card root");
    let tags_row = wrapper
        .query_selector(".lesson-tags-row")
        .unwrap()
        .expect("tags row renders above the card");
    assert!(
        tags_row.query_selector(".audio-btn").unwrap().is_none(),
        "header audio must not live in the tags row (#2647 slice 9)"
    );
    assert!(
        card.query_selector(".audio-btn").unwrap().is_some(),
        "header audio must render inside the card's top-right slot"
    );

    let title = card
        .query_selector(".flex-1 > .text-center")
        .unwrap()
        .expect("quiz title container renders");
    let title_class = title.get_attribute("class").unwrap_or_default();
    assert!(
        title_class.contains("px-12") && title_class.contains("sm:px-0"),
        "the mobile title must reserve the audio slot symmetrically; got: {title_class}"
    );
}

#[wasm_bindgen_test]
async fn yesno_card_header_audio_is_inside_card_and_title_reserves_slot() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <YesNoCardView
                yesno_card=yesno_fixture(true)
                show_result=Signal::from(false)
                selected_answer=None
                on_answer=Callback::new(|_: bool| {})
                on_dont_know=Callback::new(|()| {})
                dont_know_selected=Signal::from(false)
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"lesson-card-root\"]")
        .unwrap()
        .expect("yes/no card root");
    let tags_row = wrapper
        .query_selector(".lesson-tags-row")
        .unwrap()
        .expect("tags row renders above the card");
    assert!(
        tags_row.query_selector(".audio-btn").unwrap().is_none(),
        "header audio must not live in the tags row (#2647 slice 9)"
    );
    assert!(
        card.query_selector(".audio-btn").unwrap().is_some(),
        "header audio must render inside the card's top-right slot"
    );

    let title = card
        .query_selector(".flex-1 > .text-center")
        .unwrap()
        .expect("yes/no title container renders");
    let title_class = title.get_attribute("class").unwrap_or_default();
    assert!(
        title_class.contains("px-12") && title_class.contains("sm:px-0"),
        "the mobile title must reserve the audio slot symmetrically; got: {title_class}"
    );
}

#[wasm_bindgen_test]
async fn lesson_card_header_audio_is_inside_card() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <super::lesson_card::LessonCard
                card=vocab_card_fixture("温度")
                show_answer=Signal::from(false)
                is_reversed=false
                on_show_answer=Callback::new(|()| {})
                grammar_info=None
                native_language=origa::domain::NativeLanguage::Russian
                known_kanji=Signal::derive(HashSet::new)
                audio_path=None
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector("[data-testid=\"lesson-card-root\"]")
        .unwrap()
        .expect("lesson card root");
    let tags_row = wrapper
        .query_selector(".lesson-tags-row")
        .unwrap()
        .expect("tags row renders above the card");
    assert!(
        tags_row.query_selector(".audio-btn").unwrap().is_none(),
        "header audio must not live in the tags row (#2647 slice 9)"
    );
    assert!(
        card.query_selector(".audio-btn").unwrap().is_some(),
        "header audio must render inside the card's top-right slot"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// uwuwu#2824: detached spawn_local first-poll reads after disposal
// (lesson path of the RUST-5/6 cascade). A disposed read traps and
// kills the runner — that IS the failure signal for this family.
// ═══════════════════════════════════════════════════════════════════════

/// uwuwu#2824: `WordExampleLine`'s detached load spawn read
/// `word.get_value()` as its first poll step — when the card advanced
/// within the same microtask checkpoint that mounted the line, the
/// poll landed after disposal and trapped (traits.rs:767, reproduced
/// red before the fix). The word now travels into the task as an
/// owned value; reaching the end of the wait loop is the assertion
/// (a disposed read kills the runner, see panic_family docs).
#[wasm_bindgen_test]
async fn word_example_line_unmounted_before_spawn_poll_survives() {
    let wrapper = create_wrapper();
    let handle = crate::test_support::mount_disposable(&wrapper, move || {
        provide_i18n();
        view! {
            <super::word_example_line::WordExampleLine
                word="probe".to_string()
                known_kanji=HashSet::new()
                native_language=origa::domain::NativeLanguage::Russian
            />
        }
        .into_any()
    });
    drop(handle);
    for _ in 0..20 {
        tick().await;
        gloo_timers::future::TimeoutFuture::new(50).await;
    }
}

/// uwuwu#2824: `TranslatorText`'s detached tokenize spawn read
/// `native_lang.get()` as its first poll step. First-poll reads trap
/// when the component is disposed before the poll runs. The language
/// is now captured by value in the component body, where the owner
/// is alive.
#[wasm_bindgen_test]
async fn translator_unmounted_before_spawn_poll_survives() {
    let wrapper = create_wrapper();
    let handle = crate::test_support::mount_disposable(&wrapper, move || {
        provide_i18n();
        view! {
            <crate::ui_components::TranslatorText
                text="日本語の例文です".to_string()
                native_language=Signal::from(origa::domain::NativeLanguage::Russian)
            />
        }
        .into_any()
    });
    drop(handle);
    for _ in 0..20 {
        tick().await;
        gloo_timers::future::TimeoutFuture::new(50).await;
    }
}

// ═══════════════════════════════════════════════════════════════════════
// uwuwu#2824 round 2: the /lesson cascade mechanism — the global
// audio registry's on_stop hook (registered by AudioPlayer's toggle)
// read `audio_ref.get()` when fired by stop_current_audio() calls
// from answer speech and advance cleanup, i.e. inside effect-task
// polls, after the card was disposed: panic traits.rs:394 in the
// stopping task, then the trapped task's next poll panics on the
// js-sys borrow (RUST-6 shape). Drives the real container per
// branch: answer → rating → forced advance/unmount while async
// work (repo/tokenizer/audio) is still pending. The panic detector
// (pattern from know_confirm_dispose) fails the test on any panic
// escaping into a spawned task; the chained hook prints its location.
// ═══════════════════════════════════════════════════════════════════════

mod cascade_dispose_hunt {
    use super::*;
    use crate::test_support::{arm_task_panic_detector, assert_no_task_panic};
    use ulid::Ulid;

    fn press_key(key: &str) {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        let event = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("keydown event");
        web_sys::window()
            .expect("window")
            .document()
            .expect("document")
            .dispatch_event(&event)
            .expect("dispatch keydown");
    }

    #[wasm_bindgen_test]
    async fn answer_rating_advance_dispose_survives_all_branches() {
        assert!(
            arm_task_panic_detector().await,
            "task-panic detector must arm"
        );

        for branch in 0..8usize {
            assert!(
                arm_task_panic_detector().await,
                "task-panic detector must arm"
            );
            let (set_state, get_state) =
                shared_cell::<RwSignal<crate::pages::lesson::lesson_state::LessonState>>();
            let (set_completed, get_completed) = shared_cell::<RwSignal<bool>>();
            let (set_drive, get_drive) = shared_cell::<u8>();
            let (set_answer_only, get_answer_only) = shared_cell::<bool>();
            let wrapper = create_wrapper();
            let wanted = branch;
            let handle = mount_with_router_and_stores(&wrapper, None, move || {
                let i18n = crate::i18n::use_i18n();
                let writing_marker = crate::i18n::td_string!(
                    i18n.get_locale_untracked(),
                    lesson.writing_card_kanji_only
                )
                .to_string();
                let cards = all_branch_cards(&writing_marker);
                let (card, _marker, answer_only, drive) = &cards[wanted];
                set_answer_only.set(Some(*answer_only));
                set_drive.set(Some(match drive {
                    BranchDrive::Rate => 0,
                    BranchDrive::Next => 1,
                    BranchDrive::MultiNext => 2,
                }));
                provide_context(StoredValue::<()>::new(()));
                let mut state = crate::pages::lesson::lesson_state::LessonState::default();
                for c in [
                    card.clone(),
                    origa::domain::LessonCard::new(
                        Ulid::new(),
                        origa::domain::LessonCardView::Normal(vocab_card_fixture("fillerword")),
                        false,
                    ),
                ] {
                    let slot = Ulid::new();
                    state.cards.insert(slot, c);
                    state.card_ids.push(slot);
                }
                state.core_count = 2;
                let lesson_state = RwSignal::new(state);
                let pitch_ready = RwSignal::new(true);
                let audio_mode_active =
                    crate::pages::lesson::lesson_state::create_audio_mode_active(
                        lesson_state,
                        RwSignal::new(0),
                        RwSignal::new(false),
                        pitch_ready,
                        RwSignal::new(origa::domain::NativeLanguage::Russian),
                    );
                let mut ctx = lesson_context();
                ctx.lesson_state = lesson_state;
                let is_completed = RwSignal::new(false);
                set_completed.set(Some(is_completed));
                ctx.is_completed = is_completed;
                ctx.audio_mode_active = audio_mode_active;
                provide_context(ctx);
                set_state.set(Some(lesson_state));
                view! {
                    <crate::pages::lesson::lesson_card_container::LessonCardContainer />
                }
                .into_any()
            });

            let lesson_state = get_state.get().expect("captured state");
            let is_completed = get_completed.get().expect("captured completion");
            let answer_only = get_answer_only.get().expect("captured answer flag");
            let drive = get_drive.get().expect("captured drive");

            if !answer_only {
                let _ = wait_until(
                    || {
                        wrapper
                            .query_selector("[data-testid=\"lesson-card-root\"]")
                            .is_ok_and(|el| el.is_some())
                    },
                    40,
                    25,
                )
                .await;
            } else {
                for _ in 0..5 {
                    tick().await;
                }
            }

            // Answer, then rating/next, with only minimal ticks between:
            // async continuations (repo, tokenizer, audio) are still
            // pending when the forced advance unmounts the card.
            match drive {
                0 => {
                    lesson_state.update(|s| s.showing_answer = true);
                    press_key("1");
                },
                1 => {
                    press_key("1");
                },
                _ => {
                    press_key("1");
                    tick().await;
                    press_key("Enter");
                },
            }
            tick().await;
            tick().await;

            // Click «Далее» when the branch armed it (production path).
            let next_visible = wait_until(
                || {
                    wrapper
                        .query_selector("[data-testid=\"lesson-card-next-btn\"]")
                        .is_ok_and(|b| b.is_some())
                },
                20,
                10,
            )
            .await;
            if next_visible && drive != 0 {
                wrapper
                    .query_selector("[data-testid=\"lesson-card-next-btn\"]")
                    .expect("next button")
                    .expect("next button present")
                    .unchecked_into::<web_sys::HtmlElement>()
                    .click();
            }
            tick().await;
            tick().await;

            // Production advance: the rating/next continuation runs
            // from its spawn_local after the repository round-trip.
            let advanced = wait_until(
                || lesson_state.get_untracked().current_index == 1 || is_completed.get_untracked(),
                100,
                30,
            )
            .await;
            let _ = advanced;

            // Forced advance fallback: unmount the branch card while
            // its tasks may still be suspended at awaits (repo/tokenizer/audio).
            if lesson_state.get_untracked().current_index == 0 && !is_completed.get_untracked() {
                lesson_state.update(|s| {
                    s.current_index = 1;
                    s.showing_answer = false;
                    s.waiting_for_next = false;
                    s.pending_rating = None;
                });
            }
            for _ in 0..25 {
                tick().await;
                gloo_timers::future::TimeoutFuture::new(30).await;
            }
            assert_no_task_panic(&format!("branch {branch} after advance"));

            // Page leave: dispose the whole container with whatever is
            // still pending, then let suspended tasks resume.
            drop(handle);
            for _ in 0..15 {
                tick().await;
                gloo_timers::future::TimeoutFuture::new(30).await;
            }
            assert_no_task_panic(&format!("branch {branch} after dispose"));
        }
    }

    fn click_first(wrapper: &web_sys::Element, selector: &str) -> bool {
        match wrapper.query_selector(selector) {
            Ok(Some(el)) => {
                el.unchecked_into::<web_sys::HtmlElement>().click();
                true
            },
            _ => false,
        }
    }

    /// Production click flow on the phrase branch: option select →
    /// token tap on the answer side → Next (rating) → dispose, with
    /// the tokenizer/audio continuations still landing afterwards.
    #[wasm_bindgen_test]
    async fn phrase_dom_clicks_survive() {
        assert!(
            arm_task_panic_detector().await,
            "task-panic detector must arm"
        );
        for variant in 0..3 {
            assert!(
                arm_task_panic_detector().await,
                "task-panic detector must arm"
            );
            let (set_state, get_state) =
                shared_cell::<RwSignal<crate::pages::lesson::lesson_state::LessonState>>();
            let wrapper = create_wrapper();
            let handle = mount_with_router_and_stores(&wrapper, None, move || {
                provide_context(StoredValue::<()>::new(()));
                let phrase = origa::domain::LessonCard::new(
                    Ulid::new(),
                    origa::domain::LessonCardView::PhraseListen {
                        card: origa::domain::Card::Phrase(origa::domain::PhraseCard::new(
                            Ulid::new(),
                        )),
                        audio_file: "phrases/audio/none.opus".to_string(),
                        options: vec![
                            origa::domain::QuizOption::new("答え".to_string(), true, None),
                            origa::domain::QuizOption::new("別の答え".to_string(), false, None),
                        ],
                    },
                    false,
                );
                let mut state = crate::pages::lesson::lesson_state::LessonState::default();
                for c in [
                    phrase,
                    origa::domain::LessonCard::new(
                        Ulid::new(),
                        origa::domain::LessonCardView::Normal(vocab_card_fixture("fillerword")),
                        false,
                    ),
                ] {
                    let slot = Ulid::new();
                    state.cards.insert(slot, c);
                    state.card_ids.push(slot);
                }
                state.core_count = 2;
                let lesson_state = RwSignal::new(state);
                let pitch_ready = RwSignal::new(true);
                let audio_mode_active =
                    crate::pages::lesson::lesson_state::create_audio_mode_active(
                        lesson_state,
                        RwSignal::new(0),
                        RwSignal::new(false),
                        pitch_ready,
                        RwSignal::new(origa::domain::NativeLanguage::Russian),
                    );
                let mut ctx = lesson_context();
                ctx.lesson_state = lesson_state;
                ctx.audio_mode_active = audio_mode_active;
                provide_context(ctx);
                set_state.set(Some(lesson_state));
                view! {
                    <crate::pages::lesson::lesson_card_container::LessonCardContainer />
                }
                .into_any()
            });
            let _lesson_state = get_state.get().expect("captured state");

            // Wait for the question side (options rendered).
            let _ = wait_until(
                || {
                    wrapper
                        .query_selector("[data-testid=\"quiz-option-0\"]")
                        .is_ok_and(|el| el.is_some())
                },
                80,
                50,
            )
            .await;

            match variant {
                0 => {
                    // Select option, then Next rating with no ticks between
                    // the clicks beyond the button appearing.
                    click_first(&wrapper, "[data-testid=\"quiz-option-0\"]");
                    let _ = wait_until(
                        || {
                            wrapper
                                .query_selector("[data-testid=\"lesson-card-next-btn\"]")
                                .is_ok_and(|el| el.is_some())
                        },
                        40,
                        10,
                    )
                    .await;
                    click_first(&wrapper, "[data-testid=\"lesson-card-next-btn\"]");
                },
                1 => {
                    // Audio replay, token tap on the answer side, then Next.
                    click_first(&wrapper, ".audio-player-btn");
                    click_first(&wrapper, "[data-testid=\"quiz-option-0\"]");
                    let _ = wait_until(
                        || {
                            wrapper
                                .query_selector(".token-word")
                                .is_ok_and(|el| el.is_some())
                        },
                        80,
                        50,
                    )
                    .await;
                    click_first(&wrapper, ".token-word");
                    tick().await;
                    let _ = wait_until(
                        || {
                            wrapper
                                .query_selector("[data-testid=\"lesson-card-next-btn\"]")
                                .is_ok_and(|el| el.is_some())
                        },
                        40,
                        10,
                    )
                    .await;
                    click_first(&wrapper, "[data-testid=\"lesson-card-next-btn\"]");
                },
                _ => {
                    // Select, token tap, dispose mid-tokenizer/audio.
                    click_first(&wrapper, "[data-testid=\"quiz-option-0\"]");
                    tick().await;
                    click_first(&wrapper, ".token-word");
                },
            }

            for _ in 0..40 {
                tick().await;
                gloo_timers::future::TimeoutFuture::new(50).await;
            }
            assert_no_task_panic(&format!("phrase DOM variant {variant} after rating"));
            drop(handle);
            for _ in 0..20 {
                tick().await;
                gloo_timers::future::TimeoutFuture::new(50).await;
            }
            assert_no_task_panic(&format!("phrase DOM variant {variant} after dispose"));
        }
    }

    /// Direct PhraseCardView: the answer swap mounts TranslatorText
    /// (tokenize spawn pending on the dictionary) and AudioPlayer;
    /// disposing the card before those settle must not panic.
    #[wasm_bindgen_test]
    async fn phrase_card_answer_swap_dispose_survives() {
        assert!(
            arm_task_panic_detector().await,
            "task-panic detector must arm"
        );
        assert!(
            arm_task_panic_detector().await,
            "task-panic detector must arm"
        );
        let (set_show, get_show) = shared_cell::<RwSignal<bool>>();
        let wrapper = create_wrapper();
        let handle = crate::test_support::mount_disposable(&wrapper, move || {
            provide_i18n();
            provide_context(lesson_context());
            let show_result = RwSignal::new(false);
            set_show.set(Some(show_result));
            view! {
                <crate::pages::lesson::phrase_card::PhraseCardView
                    card_type=crate::pages::lesson::card_type::CardType::Phrase
                    audio_file="none.opus".to_string()
                    options=vec![
                        origa::domain::QuizOption::new("答え".to_string(), true, None),
                        origa::domain::QuizOption::new("別の答え".to_string(), false, None),
                    ]
                    show_result=Signal::from(show_result)
                    selected_option=None
                    on_select_option=Callback::new(|_| {})
                    on_dont_know=Callback::new(|_| {})
                    dont_know_selected=false
                    phrase_text=Some("これは例の文です。".to_string())
                    known_kanji=Signal::derive(HashSet::new)
                    waiting_for_next=Signal::from(false)
                    on_next_card=Callback::new(|_| {})
                />
            }
            .into_any()
        });
        let show_result = get_show.get().expect("captured show_result");
        for _ in 0..10 {
            tick().await;
        }
        // Answer swap: TranslatorText mounts and starts tokenizing.
        show_result.set(true);
        tick().await;
        tick().await;
        // Advance/unmount while tokenize + audio are pending.
        drop(handle);
        for _ in 0..40 {
            tick().await;
            gloo_timers::future::TimeoutFuture::new(50).await;
        }
        assert_no_task_panic("phrase card answer swap + dispose");
    }

    /// Direct QuizCardView: select (answer swap + option speech) with
    /// minimal ticks, then dispose while speech/tokenizer work may
    /// still be pending.
    #[wasm_bindgen_test]
    async fn quiz_card_select_dispose_survives() {
        assert!(
            arm_task_panic_detector().await,
            "task-panic detector must arm"
        );
        assert!(
            arm_task_panic_detector().await,
            "task-panic detector must arm"
        );
        let (set_show, get_show) = shared_cell::<RwSignal<bool>>();
        let wrapper = create_wrapper();
        let handle = crate::test_support::mount_disposable(&wrapper, move || {
            provide_i18n();
            provide_context(lesson_context());
            let show_result = RwSignal::new(false);
            set_show.set(Some(show_result));
            view! {
                <super::super::quiz_card::QuizCardView
                    quiz_card=quiz_card_fixture(origa::domain::QuizMode::Single, "quizopt1")
                    show_result=Signal::from(show_result)
                    selected_option=None
                    on_select_option=Callback::new(|_| {})
                    on_dont_know=Callback::new(|_| {})
                    dont_know_selected=Signal::from(false)
                    native_language=origa::domain::NativeLanguage::Russian
                    known_kanji=Signal::derive(HashSet::new)
                    waiting_for_next=Signal::from(false)
                    on_next_card=Callback::new(|_| {})
                />
            }
            .into_any()
        });
        let show_result = get_show.get().expect("captured show_result");
        for _ in 0..10 {
            tick().await;
        }
        show_result.set(true);
        tick().await;
        drop(handle);
        for _ in 0..30 {
            tick().await;
            gloo_timers::future::TimeoutFuture::new(50).await;
        }
        assert_no_task_panic("quiz card select + dispose");
    }
}
