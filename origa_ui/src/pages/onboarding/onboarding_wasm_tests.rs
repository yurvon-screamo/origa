//! WASM render tests for `pages/onboarding` step components: `IntroStep`.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::i18n::Locale;
use crate::pages::onboarding::apps_step::AppsStep;
use crate::pages::onboarding::intro_step::IntroStep;
use crate::pages::onboarding::jlpt_step::JlptStep;
use crate::pages::onboarding::load_step::LoadStep;
use crate::pages::onboarding::onboarding_state::OnboardingState;
use crate::pages::onboarding::summary_step::SummaryStep;
use crate::test_support::{create_wrapper, mount_with_i18n, shared_cell};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// IntroStep
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn intro_step_renders_title_subtitle_and_language_bar() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let lang = RwSignal::new(origa::domain::NativeLanguage::Russian);
        let username = RwSignal::new(String::new());
        view! { <IntroStep selected_language=lang username=username test_id="is1" /> }.into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"intro-step-language-bar\"]")
            .unwrap()
            .is_some(),
        "language bar must render"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"intro-step-title\"]")
            .unwrap()
            .is_some(),
        "title must render"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"intro-step-subtitle\"]")
            .unwrap()
            .is_some(),
        "subtitle must render"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"intro-lang-toggle\"]")
            .unwrap()
            .is_some(),
        "the language toggle must be embedded"
    );
}

#[wasm_bindgen_test]
async fn intro_step_language_toggle_switches_signal() {
    let wrapper = create_wrapper();
    let (set_lang, get_lang) = shared_cell::<RwSignal<origa::domain::NativeLanguage>>();
    mount_with_i18n(&wrapper, move || {
        let lang = RwSignal::new(origa::domain::NativeLanguage::Russian);
        set_lang.set(Some(lang));
        let username = RwSignal::new(String::new());
        view! { <IntroStep selected_language=lang username=username test_id="is2" /> }.into_any()
    });
    let lang = get_lang.get().expect("captured");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"lang-toggle-en\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        lang.get(),
        origa::domain::NativeLanguage::English,
        "the embedded toggle must drive the signal"
    );
}

#[wasm_bindgen_test]
async fn intro_step_name_input_prefilled_from_profile_username() {
    let wrapper = create_wrapper();
    let (set_username, get_username) = shared_cell::<RwSignal<String>>();
    mount_with_i18n(&wrapper, move || {
        let username = RwSignal::new("ivan.petrov".to_string());
        set_username.set(Some(username));
        let lang = RwSignal::new(origa::domain::NativeLanguage::Russian);
        view! { <IntroStep selected_language=lang username=username test_id="is3" /> }.into_any()
    });
    tick().await;

    let input = wrapper
        .query_selector("[data-testid=\"intro-step-name-input\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert_eq!(
        input.value(),
        "ivan.petrov",
        "the name input must be prefilled with the stored username"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"intro-step-name-label\"]")
            .unwrap()
            .is_some(),
        "the name label must render"
    );

    // Typing into the input must drive the shared signal that the intro
    // step's Next button commits.
    input.set_value("");
    input
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    let username = get_username.get().expect("captured");
    assert!(
        username.get_untracked().is_empty(),
        "clearing the input must clear the signal value"
    );
}

/// Mount helper providing the `RwSignal<OnboardingState>` context the step
/// components require.
fn mount_onboarding_step<F>(wrapper: &web_sys::Element, f: F)
where
    F: FnOnce() -> AnyView + 'static,
{
    use crate::test_support::mount_with_i18n;
    mount_with_i18n(wrapper, move || {
        let state = RwSignal::new(OnboardingState::new());
        provide_context(state);
        f()
    });
}

// ═══════════════════════════════════════════════════════════════════════
// ScoringFinishButton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn scoring_finish_button_shows_loading_state_while_finishing() {
    use crate::pages::onboarding::scoring_finish_button::ScoringFinishButton;

    let wrapper = create_wrapper();
    let (set_finishing, get_finishing) = shared_cell::<RwSignal<bool>>();
    let (set_invoked, get_invoked) = shared_cell::<RwSignal<bool>>();
    let (set_completing_label, get_completing_label) = shared_cell::<String>();
    mount_with_i18n(&wrapper, move || {
        let i18n = crate::i18n::use_i18n();
        set_completing_label.set(Some(
            crate::i18n::td_string!(i18n.get_locale_untracked(), onboarding.completing).to_string(),
        ));
        let is_finishing = RwSignal::new(false);
        let invoked = RwSignal::new(false);
        set_finishing.set(Some(is_finishing));
        set_invoked.set(Some(invoked));
        // Mirrors `create_on_finish_callback`: the callback flips the loading
        // flag before its async work runs.
        let on_finish = Callback::new(move |_: ()| {
            is_finishing.set(true);
            invoked.set(true);
        });
        view! {
            <ScoringFinishButton is_finishing on_finish test_id="sfb1" />
        }
        .into_any()
    });
    let is_finishing = get_finishing.get().expect("captured");
    let invoked = get_invoked.get().expect("captured");
    let completing_label = get_completing_label.take().expect("label captured");
    tick().await;

    // Act: click Finish
    wrapper
        .query_selector("[data-testid=\"sfb1\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>()
        .click();
    tick().await;

    // Assert: the callback ran and the button entered its loading state
    assert!(invoked.get(), "click must invoke the finish callback");
    assert!(is_finishing.get(), "callback must flip the loading flag");
    let button = wrapper
        .query_selector("[data-testid=\"sfb1\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(
        button.disabled(),
        "the finish button must be disabled while finishing"
    );
    assert_eq!(
        button.get_attribute("data-loading").as_deref(),
        Some("true"),
        "the finish button must flag data-loading while finishing"
    );
    assert!(
        button
            .text_content()
            .as_deref()
            .is_some_and(|text| text.contains(&completing_label)),
        "the finish button must swap its label to the completing text while finishing; got {:?}",
        button.text_content()
    );
    // `onboarding_complete` is programmatic now (uwuwu#2594 D-class):
    // the button itself carries no declarative tracker attributes.
    assert!(
        button.get_attribute("data-umami-event").is_none(),
        "finish button must not carry a declarative data-umami-event"
    );
    assert!(
        button.get_attribute("data-umami-event-locale").is_none(),
        "finish button must not carry data-umami-event-locale"
    );
    assert!(
        button.get_attribute("data-umami-event-device").is_none(),
        "finish button must not carry data-umami-event-device"
    );
}

/// The finish callback entry queues `onboarding_complete` (pinned at
/// the `track_onboarding_complete` helper the callback calls first;
/// the callback wiring itself is one line at the entry point).
#[wasm_bindgen_test]
fn onboarding_complete_queues_with_locale_and_device_props() {
    use crate::test_support::{pending_umami_event_names, reset_umami_globals};

    let window = web_sys::window().expect("window in browser test");
    reset_umami_globals(&window);

    crate::pages::onboarding::telemetry::track_onboarding_complete(
        "ru",
        Some(origa::domain::JapaneseLevel::N3),
    );

    assert_eq!(
        pending_umami_event_names(&window),
        ["onboarding_complete"],
        "the finish entry must queue onboarding_complete exactly once"
    );

    // The name promises properties too: the queued entry's data must
    // carry the locale passed in and a device classification — the
    // funnel slices by both (ADR-054 §5.1), so a dropped prop must
    // fail here, not only in e2e.
    let pending_value =
        js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
            .expect("pending queue installed");
    let pending: js_sys::Array = pending_value.dyn_into().expect("pending queue is an array");
    assert_eq!(pending.length(), 1, "exactly one queued entry");
    let data = js_sys::Reflect::get(&pending.get(0), &wasm_bindgen::JsValue::from_str("data"))
        .expect("queued data");
    let locale = js_sys::Reflect::get(&data, &wasm_bindgen::JsValue::from_str("locale"))
        .expect("queued locale prop")
        .as_string()
        .expect("queued locale is a string");
    assert_eq!(
        locale, "ru",
        "the locale passed to the helper must be queued"
    );
    let device = js_sys::Reflect::get(&data, &wasm_bindgen::JsValue::from_str("device"))
        .expect("queued device prop")
        .as_string()
        .expect("queued device is a string");
    assert!(
        !device.is_empty(),
        "the device classification prop must be queued non-empty"
    );
    reset_umami_globals(&window);
}

// ═══════════════════════════════════════════════════════════════════════
// JlptStep
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn jlpt_step_renders_level_options() {
    let wrapper = create_wrapper();
    mount_onboarding_step(&wrapper, || view! { <JlptStep test_id="js1" /> }.into_any());
    tick().await;

    let step = wrapper
        .query_selector("[data-testid=\"js1\"]")
        .unwrap()
        .unwrap();
    assert!(
        step.query_selector("[data-testid=\"jlpt-step-title\"]")
            .unwrap()
            .is_some(),
        "title must render"
    );
    // Level options: none + N5..N1 = 6 clickable rows. The "none" label is
    // localized (its test id differs per locale); N5..N1 are stable.
    for code in ["n5", "n4", "n3", "n2", "n1"] {
        let found = step
            .query_selector(&format!("[data-testid=\"jlpt-option-{code}\"]"))
            .unwrap()
            .is_some();
        assert!(found, "level option {code} must render");
    }
    let all_options = step
        .query_selector_all("div[data-testid^=\"jlpt-option-\"]")
        .unwrap()
        .length();
    assert_eq!(
        all_options, 6,
        "none + five levels must render; got {all_options}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// AppsStep
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn apps_step_renders_without_available_sets() {
    let wrapper = create_wrapper();
    mount_onboarding_step(&wrapper, || view! { <AppsStep test_id="as1" /> }.into_any());
    tick().await;

    // No available sets → the step still renders its heading copy.
    let step = wrapper
        .query_selector("[data-testid=\"as1\"]")
        .unwrap()
        .unwrap();
    assert!(!step.text_content().unwrap().is_empty());
}

// ═══════════════════════════════════════════════════════════════════════
// LoadStep
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn load_step_selection_updates_onboarding_state() {
    let wrapper = create_wrapper();
    let (set_state, get_state) = shared_cell::<RwSignal<OnboardingState>>();
    mount_with_i18n(&wrapper, move || {
        let state = RwSignal::new(OnboardingState::new());
        set_state.set(Some(state));
        provide_context(state);
        view! { <LoadStep test_id="ls1" /> }.into_any()
    });
    let state = get_state.get().expect("captured");
    tick().await;

    // The daily-load list offers six options; clicking one syncs the state
    wrapper
        .query_selector("[data-testid=\"daily-load-option-maximum\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;

    assert_eq!(
        state.get().daily_load,
        origa::domain::DailyLoad::Maximum,
        "load selection must propagate into the onboarding state"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Import progress line
// ═══════════════════════════════════════════════════════════════════════

/// The summary step's live progress line interpolates `{done}`/`{total}`
/// into the locale template for every counting phase and renders the save
/// phase as a bare label — raw `{done}` braces must never reach the UI
/// (the locale-drift guard renders appended counters instead).
#[wasm_bindgen_test]
async fn import_progress_line_interpolates_counters_and_bares_the_save_label() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::i18n::{Locale, use_i18n};
    use origa::use_cases::{ImportPhase, ImportProgressEvent};

    // Arrange — capture one rendered line per phase inside the i18n scope.
    let lines: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = lines.clone();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let i18n = use_i18n();
        i18n.set_locale(Locale::ru);
        let events = [
            (ImportPhase::FetchSets, 3, 8),
            (ImportPhase::Vocabulary, 16, 184),
            (ImportPhase::Grammar, 0, 5),
            (ImportPhase::Kanji, 100, 250),
            (ImportPhase::Saving, 0, 1),
        ];
        for (phase, done, total) in events {
            sink.borrow_mut().push(super::import_progress_line(
                i18n,
                ImportProgressEvent { phase, done, total },
            ));
        }
        view! { <div /> }.into_any()
    });

    // Assert — exact RU copy with interpolated counters, no raw braces.
    let lines = lines.borrow().clone();
    assert_eq!(
        lines,
        vec![
            "Загрузка наборов 3/8…".to_string(),
            "Импорт слов 16/184…".to_string(),
            "Грамматика 0/5…".to_string(),
            "Кандзи 100/250…".to_string(),
            "Сохранение…".to_string(),
        ],
        "counting phases interpolate counters; saving is a bare label"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// JLPT: native radio group + ru title comma (2261)
// ═══════════════════════════════════════════════════════════════════════

fn checked_radio_count(root: &web_sys::Element) -> u32 {
    let inputs = root
        .query_selector_all("input[type=\"radio\"][name=\"jlpt-level\"]")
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
async fn jlpt_step_title_has_comma_and_exactly_one_native_radio_checked() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let state = RwSignal::new(OnboardingState::new());
        provide_context(state);
        view! { <JlptStep test_id="js2261" /> }.into_any()
    });
    tick().await;
    // The ru title is asserted on the key directly: rendered t! text in the
    // manual test mount does not re-render on locale switches, while the
    // comma defect lives in the ru string itself.
    assert_eq!(
        crate::i18n::td_string!(Locale::ru, onboarding.jlpt.title).to_string(),
        "Выберите уровень JLPT, которого вы хотите достичь",
        "ru JLPT title must carry the comma before the clause"
    );

    let step = wrapper
        .query_selector("[data-testid=\"js2261\"]")
        .unwrap()
        .unwrap();
    let title = step
        .query_selector("[data-testid=\"jlpt-step-title\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap_or_default();
    assert!(!title.is_empty(), "title must render");

    let radios = step
        .query_selector_all("input[type=\"radio\"][name=\"jlpt-level\"]")
        .unwrap();
    assert_eq!(
        radios.length(),
        6,
        "six levels must be one native radio group; got {}",
        radios.length()
    );
    assert_eq!(
        checked_radio_count(&step),
        1,
        "default (unknown level) must be the single checked radio"
    );
    let n5_radio_aria = step
        .query_selector("[data-testid=\"jlpt-option-n5-radio\"]")
        .unwrap()
        .unwrap()
        .get_attribute("aria-label");
    assert_eq!(
        n5_radio_aria.as_deref(),
        Some("N5"),
        "the native radio must carry the level name as its accessible name"
    );
    // Every radio in the group must carry its own accessible name (2261
    // review): a screen reader steps through the group by name, so a
    // copy-pasted or missing label on any other level is the same defect.
    let mut aria_labels: Vec<String> = Vec::new();
    for i in 0..radios.length() {
        let input = radios
            .item(i)
            .unwrap()
            .unchecked_into::<web_sys::HtmlInputElement>();
        let aria = input.get_attribute("aria-label").unwrap_or_default();
        assert!(
            !aria.is_empty(),
            "every jlpt-level radio must carry a non-empty aria-label"
        );
        aria_labels.push(aria);
    }
    aria_labels.sort();
    aria_labels.dedup();
    assert_eq!(
        aria_labels.len(),
        6,
        "each of the six radios must carry a distinct level name; got {aria_labels:?}"
    );

    // Act: pick N5 by clicking its row, then N3 — the mark must move.
    step.query_selector("[data-testid=\"jlpt-option-n5\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;
    assert_eq!(
        checked_radio_count(&step),
        1,
        "exactly one radio stays checked after picking N5"
    );

    step.query_selector("[data-testid=\"jlpt-option-n3\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    tick().await;
    assert_eq!(
        checked_radio_count(&step),
        1,
        "exactly one radio stays checked after picking N3"
    );
    let n3_radio = step
        .query_selector("[data-testid=\"jlpt-option-n3\"] input[type=\"radio\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert!(
        n3_radio.checked(),
        "the N3 radio must be checked after picking N3"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Summary: title follows the importing flag; bar state is a pure function (2261)
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn summary_step_title_switches_to_importing_while_import_runs() {
    let wrapper = create_wrapper();
    let (set_importing, get_importing) = shared_cell::<RwSignal<bool>>();
    mount_with_i18n(&wrapper, move || {
        let state = RwSignal::new(OnboardingState::new());
        provide_context(state);
        let is_importing = RwSignal::new(false);
        set_importing.set(Some(is_importing));
        view! { <SummaryStep is_importing test_id="ss2261" /> }.into_any()
    });
    let is_importing = get_importing.get().expect("captured");
    tick().await;

    let title = || {
        wrapper
            .query_selector("[data-testid=\"summary-step-title\"]")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap_or_default()
    };
    assert_eq!(
        title(),
        "Ready to import",
        "idle title before import starts"
    );

    is_importing.set(true);
    tick().await;
    assert_eq!(
        title(),
        "Importing",
        "title must tell the truth while the import runs, even before the first progress event"
    );
}

/// The accordion header for a type carries the set count only; the
/// per-type word count left the header (decision D4, uwuwu#2648) —
/// totals live in the summary heading and per-set details inside the
/// expanded accordion.
#[wasm_bindgen_test]
async fn summary_step_type_header_has_sets_only_and_words_detail_in_accordion() {
    use leptos_icons::Icon;
    use origa::domain::{JapaneseLevel, WellKnownSetMeta};

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let mut state = OnboardingState::new();
        state.sets_to_import = vec![WellKnownSetMeta {
            id: "jlpt_n5".into(),
            set_type: "Jlpt".into(),
            level: JapaneseLevel::N5,
            title_ru: "JLPT N5".into(),
            title_en: "JLPT N5".into(),
            desc_ru: String::new(),
            desc_en: String::new(),
            title_ko: String::new(),
            desc_ko: String::new(),
            title_vi: String::new(),
            desc_vi: String::new(),
            word_count: 23,
        }];
        provide_context(RwSignal::new(state));
        view! {
            <div>
                <SummaryStep test_id="ss2648" />
                <div data-testid="ref-summary-chevron">
                    <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    let header = wrapper
        .query_selector("[data-testid=\"summary-step-accordion-header\"]")
        .unwrap()
        .expect("type accordion header must render");
    let header_chevron = header
        .query_selector("svg")
        .unwrap()
        .expect("the accordion header must render the disclosure chevron glyph");
    let reference_chevron = wrapper
        .query_selector("[data-testid=\"ref-summary-chevron\"] svg")
        .unwrap()
        .expect("reference LuChevronDown svg");
    assert_eq!(
        header_chevron.inner_html(),
        reference_chevron.inner_html(),
        "the accordion header must use the LuChevronDown glyph"
    );
    let header_text = header.text_content().unwrap_or_default();
    assert!(
        header_text.contains("JLPT"),
        "header names the type; got: {header_text}"
    );
    assert!(
        header_text.contains("1"),
        "header carries the set count; got: {header_text}"
    );
    // #2647 slice 8: the accordion header carries the shared
    // DisclosureChevron icon (no empty placeholder div, no text triangle).
    assert!(
        header.query_selector("svg").unwrap().is_some(),
        "the accordion header must render the disclosure chevron glyph"
    );
    assert!(
        !header_text.contains('▼') && !header_text.contains('▲'),
        "the accordion header must not carry a text triangle; got: {header_text}"
    );
    assert!(
        !header_text.contains("23"),
        "header must not carry the per-type word count (D4); got: {header_text}"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"summary-step-type-count-Jlpt\"]")
            .unwrap()
            .is_some(),
        "set count cell stays in the header"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"summary-step-words-Jlpt\"]")
            .unwrap()
            .is_none(),
        "the removed per-type words cell must not render"
    );

    let stats = wrapper
        .query_selector("[data-testid=\"summary-step-stats\"]")
        .unwrap()
        .expect("summary heading must render")
        .text_content()
        .unwrap_or_default();
    assert!(
        stats.contains("23"),
        "summary heading keeps the total word count; got: {stats}"
    );
    let detail_words = wrapper
        .query_selector("[data-testid=\"summary-step-set-jlpt_n5-words\"]")
        .unwrap()
        .expect("per-set word count renders inside the accordion body")
        .text_content()
        .unwrap_or_default();
    assert!(
        detail_words.contains("23"),
        "per-set detail keeps its word count; got: {detail_words}"
    );
}

#[wasm_bindgen_test]
async fn import_progress_bar_state_covers_pre_event_window_saving_and_counted_phases() {
    use origa::use_cases::{ImportPhase, ImportProgressEvent};

    use super::ImportProgressBarState;

    let counted = ImportProgressEvent {
        phase: ImportPhase::Vocabulary,
        done: 16,
        total: 89,
    };
    let saving = ImportProgressEvent {
        phase: ImportPhase::Saving,
        done: 0,
        total: 1,
    };

    assert_eq!(
        super::import_progress_bar_state(false, Some(counted)),
        ImportProgressBarState::Hidden,
        "no bar while the import flag is down"
    );
    assert_eq!(
        super::import_progress_bar_state(true, None),
        ImportProgressBarState::Indeterminate,
        "pre-event window (tokenizer warmup): bar present, value unknown"
    );
    assert_eq!(
        super::import_progress_bar_state(true, Some(saving)),
        ImportProgressBarState::Indeterminate,
        "the saving phase has no countable total"
    );
    let zero_total = ImportProgressEvent {
        phase: ImportPhase::FetchSets,
        done: 0,
        total: 0,
    };
    assert_eq!(
        super::import_progress_bar_state(true, Some(zero_total)),
        ImportProgressBarState::Indeterminate,
        "a zero-total tick has no countable value (and must not divide by zero)"
    );
    assert_eq!(
        super::import_progress_bar_state(true, Some(counted)),
        ImportProgressBarState::Counted {
            done: 16,
            total: 89,
            percent: 17,
        },
        "a counted phase reports done/total and its percent"
    );
    let overflow = ImportProgressEvent {
        phase: ImportPhase::FetchSets,
        done: 200,
        total: 100,
    };
    assert_eq!(
        super::import_progress_bar_state(true, Some(overflow)),
        ImportProgressBarState::Counted {
            done: 200,
            total: 100,
            percent: 100,
        },
        "percent clamps at 100"
    );
}

#[wasm_bindgen_test]
async fn know_all_button_is_default_not_olive() {
    // #2647 slice 5: «ЗНАЮ ВСЕ» is the secondary Default button, the
    // Olive variant belongs to the «ЗНАЮ» CTA only.
    use crate::pages::onboarding::scoring_mark_all::KnowAllButton;

    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <KnowAllButton on_mark_all=Callback::new(|()| {}) /> }.into_any()
    });
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"onboarding-mark-all-known\"]")
        .unwrap()
        .unwrap();
    let class = btn.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("btn"),
        "know-all must be a btn; got: {class}"
    );
    // Default — ни один модификатор варианта: мутация в Olive/Ghost/
    // Filled/Error обязана краснеть.
    for variant_class in ["btn-olive", "btn-ghost", "btn-filled", "btn-error"] {
        assert!(
            !class.contains(variant_class),
            "know-all must be Default, not {variant_class}; got class: {class}"
        );
    }
}
