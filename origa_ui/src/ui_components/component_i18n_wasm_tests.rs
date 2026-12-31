//! Component-level WASM tests for components that require i18n context.
//!
//! These tests mount real Leptos components into a headless browser DOM.
//! Unlike `component_wasm_tests`, these components call `use_i18n()` so
//! we provide the i18n context inside the mount closure.
//!
//! Run locally:
//! ```bash
//! wasm-pack test --headless --chrome origa_ui --features csr -- component_i18n_wasm_tests
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used)] // WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
#![cfg(all(target_arch = "wasm32", test))]

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen_test::*;

use crate::i18n::Locale;
use crate::test_support::{create_wrapper, mount_disposable, mount_to_wrapper, provide_i18n};
use crate::ui_components::{
    FuriganaText, LevelSelector, Stepper, StepperStep, TranslatorText, WordTranslations,
};

wasm_bindgen_test_configure!(run_in_browser);

/// Mount a component that needs i18n context. The closure provides the
/// context inside the reactive scope before rendering the component.
fn mount_with_i18n<F>(wrapper: &web_sys::Element, f: F)
where
    F: FnOnce() -> AnyView + 'static,
{
    mount_to_wrapper(wrapper, move || {
        provide_i18n();
        f()
    });
}

/// Isolated mounts have no CDN loader. Install a minimal vocabulary so particle
/// tokens take the same popup path as in the app; the first call wins the
/// `OnceLock`, later calls are no-ops.
pub(crate) fn install_test_vocabulary() {
    use origa::dictionary::vocabulary::{VocabularyChunkData, init_vocabulary};

    let empty = "{}".to_string();
    // 魚 carries a Russian translation so the quick-add creation tests
    // can run the full from_text path against the fixture (uwuwu#1799).
    // 地 carries nine RU senses so the acquaintance-route cap pin
    // (uwuwu#920) can prove the slide builder cuts the raw dictionary
    // list to the W-9 cap of seven through the domain constructor.
    let particles = r#"{
        "が": {"ru": {"t": ["частица, указывающая на подлежащее"], "d": ""}},
        "よ": {"ru": {"t": ["частица, обозначающая вопрос или подтверждение"], "d": ""}},
        "な": {"ru": {"t": ["быть, являться (связка)"], "d": ""}},
        "魚": {"ru": {"t": ["рыба"], "d": ""}},
        "地": {"ru": {"t": ["земля", "почва", "суша", "материк", "место", "локация", "основание", "база", "грунт"], "d": ""}},
        "あいかわらず": {"ru": {"t": ["по-прежнему, как и прежде"], "d": ""}},
        "名古屋": {"ru": {"t": ["Нагоя"], "d": ""}}
    }"#;
    let _ = init_vocabulary(VocabularyChunkData {
        chunk_01: particles.to_string(),
        chunk_02: empty.clone(),
        chunk_03: empty.clone(),
        chunk_04: empty.clone(),
        chunk_05: empty.clone(),
        chunk_06: empty.clone(),
        chunk_07: empty.clone(),
        chunk_08: empty.clone(),
        chunk_09: empty.clone(),
        chunk_10: empty.clone(),
        chunk_11: empty,
    });
}

/// Offline entry for the surface-gate DOM test: `な` is a Particle POS whose
/// article is the copula (homonym, must stay plain), `よ` is a verified
/// surface with a particle article (must open the popup). Both share one
/// mount so the test proves the vocabulary really resolved — without the
/// positive control a `None` translation would pass every negative assert.
fn install_particle_gate_entry() {
    use origa::domain::{
        PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
    };
    install_precomputed_entry(
        "なよ",
        PrecomputedEntry {
            furigana_spans: vec![],
            tokens: ["な", "よ"]
                .into_iter()
                .map(|surface| PrecomputedToken {
                    surface: surface.to_string(),
                    base: surface.to_string(),
                    reading: surface.to_string(),
                    pos: PartOfSpeech::Particle,
                })
                .collect(),
        },
    );
}

// ═══════════════════════════════════════════════════════════════════════
// FuriganaText
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn furigana_plain_kana_no_ruby() {
    let wrapper = create_wrapper();
    let known: HashSet<char> = HashSet::new();
    mount_to_wrapper(&wrapper, move || {
        view! {
            <FuriganaText
                text="たべもの"
                known_kanji=known.clone()
                test_id="fur1"
            />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector("[data-testid=\"fur1\"]")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        !html.contains("<ruby"),
        "plain kana text must not produce ruby tags; got: {html}"
    );
}

#[wasm_bindgen_test]
async fn furigana_kanji_with_reading_produces_ruby() {
    let wrapper = create_wrapper();
    // Make 食 known so furiganize adds a reading
    let known: HashSet<char> = "食".chars().collect();
    mount_to_wrapper(&wrapper, move || {
        view! {
            <FuriganaText
                text="食べる"
                known_kanji=known.clone()
                test_id="fur2"
            />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector("[data-testid=\"fur2\"]")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("<ruby") || html.contains("class=\"furigana"),
        "kanji text should produce furigana markup; got: {html}"
    );
}

/// The #521 invariant: a precomputed render must not touch the tokenizer.
/// wasm-bindgen tests run sequentially on one thread, so the global
/// tokenize counter is safe to snapshot around the render here.
#[wasm_bindgen_test]
async fn furigana_precomputed_hit_renders_without_tokenizing() {
    origa::domain::install_precomputed_entry(
        "学生",
        origa::domain::PrecomputedEntry {
            furigana_spans: vec![origa::domain::AnnotatedSpan {
                text: "学生".to_string(),
                reading: Some("ガクセイ".to_string()),
                reading_spans: vec![],
            }],
            tokens: vec![],
        },
    );
    let wrapper = create_wrapper();
    let known: HashSet<char> = HashSet::new();
    let before = origa::domain::tokenize_call_count();

    mount_to_wrapper(&wrapper, move || {
        view! {
            <FuriganaText
                text="学生"
                known_kanji=known.clone()
                test_id="fur-precomputed"
            />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector("[data-testid=\"fur-precomputed\"]")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("ガクセイ"),
        "precomputed reading must render; got: {html}"
    );
    assert_eq!(
        origa::domain::tokenize_call_count(),
        before,
        "precomputed render must not call the tokenizer"
    );
    origa::domain::reset_precomputed_store();
}

#[wasm_bindgen_test]
async fn furigana_renders_text_content() {
    let wrapper = create_wrapper();
    let known: HashSet<char> = HashSet::new();
    mount_to_wrapper(&wrapper, move || {
        view! {
            <FuriganaText
                text="こんにちは"
                known_kanji=known.clone()
                test_id="fur3"
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"fur3\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        text.contains("こんにちは"),
        "FuriganaText must contain original text; got: {text}"
    );
}

#[wasm_bindgen_test]
async fn furigana_test_id_set() {
    let wrapper = create_wrapper();
    let known: HashSet<char> = HashSet::new();
    mount_to_wrapper(&wrapper, move || {
        view! {
            <FuriganaText
                text="テスト"
                known_kanji=known.clone()
                test_id="fur4"
            />
        }
        .into_any()
    });
    tick().await;

    let el = wrapper.query_selector("[data-testid=\"fur4\"]");
    assert!(
        el.is_ok_and(|e| e.is_some()),
        "FuriganaText must be findable by test_id"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Stepper
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn stepper_renders_all_steps() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let steps = vec![
            StepperStep {
                number: 1,
                label: "Intro".into(),
            },
            StepperStep {
                number: 2,
                label: "Level".into(),
            },
            StepperStep {
                number: 3,
                label: "Done".into(),
            },
        ];
        let active = RwSignal::new(1usize);
        view! {
            <Stepper steps=Signal::derive(move || steps.clone()) active=active test_id="stp1" />
        }
        .into_any()
    });
    tick().await;

    let labels = wrapper
        .query_selector_all(".stepper-label")
        .unwrap()
        .length();
    assert_eq!(labels, 3, "Stepper must render 3 labels; got: {labels}");
}

#[wasm_bindgen_test]
async fn stepper_active_step_has_active_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let steps = vec![
            StepperStep {
                number: 1,
                label: "A".into(),
            },
            StepperStep {
                number: 2,
                label: "B".into(),
            },
        ];
        let active = RwSignal::new(0usize);
        view! {
            <Stepper steps=Signal::derive(move || steps.clone()) active=active test_id="stp2" />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector(".stepper")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("stepper-step active"),
        "first step must have 'active' class; got: {html}"
    );
}

#[wasm_bindgen_test]
async fn stepper_completed_step_has_completed_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let steps = vec![
            StepperStep {
                number: 1,
                label: "A".into(),
            },
            StepperStep {
                number: 2,
                label: "B".into(),
            },
        ];
        let active = RwSignal::new(1usize);
        view! {
            <Stepper steps=Signal::derive(move || steps.clone()) active=active test_id="stp3" />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector(".stepper")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("stepper-step completed"),
        "step 0 must have 'completed' class when active=1; got: {html}"
    );
}

#[wasm_bindgen_test]
async fn stepper_pending_step_no_special_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let steps = vec![
            StepperStep {
                number: 1,
                label: "A".into(),
            },
            StepperStep {
                number: 2,
                label: "B".into(),
            },
            StepperStep {
                number: 3,
                label: "C".into(),
            },
        ];
        let active = RwSignal::new(1usize);
        view! {
            <Stepper steps=Signal::derive(move || steps.clone()) active=active test_id="stp4" />
        }
        .into_any()
    });
    tick().await;

    // Step index 2 (label "C") should be pending: just "stepper-step" without active/completed
    // Count steps without active/completed
    let all_steps = wrapper
        .query_selector_all(".stepper-step")
        .unwrap()
        .length();
    let active_steps = wrapper
        .query_selector_all(".stepper-step.active")
        .unwrap()
        .length();
    let completed_steps = wrapper
        .query_selector_all(".stepper-step.completed")
        .unwrap()
        .length();
    let pending = all_steps - active_steps - completed_steps;
    assert_eq!(
        pending, 1,
        "exactly 1 pending step expected; all={all_steps} active={active_steps} completed={completed_steps}"
    );
}

#[wasm_bindgen_test]
async fn stepper_line_between_steps() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let steps = vec![
            StepperStep {
                number: 1,
                label: "A".into(),
            },
            StepperStep {
                number: 2,
                label: "B".into(),
            },
            StepperStep {
                number: 3,
                label: "C".into(),
            },
        ];
        let active = RwSignal::new(0usize);
        view! {
            <Stepper steps=Signal::derive(move || steps.clone()) active=active test_id="stp5" />
        }
        .into_any()
    });
    tick().await;

    let lines = wrapper
        .query_selector_all(".stepper-line")
        .unwrap()
        .length();
    assert_eq!(
        lines, 2,
        "3 steps must have 2 lines between them; got: {lines}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// LevelSelector
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn level_selector_renders_all_levels() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        use origa::domain::JapaneseLevel;
        let levels = vec![JapaneseLevel::N5, JapaneseLevel::N4, JapaneseLevel::N3];
        let selected = RwSignal::new(JapaneseLevel::N5);
        view! {
            <LevelSelector
                levels=levels
                selected_level=selected
                on_select=Callback::new(|_| ())
                test_id_prefix=Signal::derive(|| "ls".to_string())
            />
        }
        .into_any()
    });
    tick().await;

    let buttons = wrapper.query_selector_all("button.btn").unwrap().length();
    assert_eq!(
        buttons, 3,
        "LevelSelector must render 3 buttons; got: {buttons}"
    );
}

#[wasm_bindgen_test]
async fn level_selector_selected_is_olive() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        use origa::domain::JapaneseLevel;
        let levels = vec![JapaneseLevel::N5, JapaneseLevel::N4];
        let selected = RwSignal::new(JapaneseLevel::N4);
        view! {
            <LevelSelector
                levels=levels
                selected_level=selected
                on_select=Callback::new(|_| ())
                test_id_prefix=Signal::derive(|| "ls".to_string())
            />
        }
        .into_any()
    });
    tick().await;

    let n4_btn = wrapper
        .query_selector("[data-testid=\"ls-n4\"]")
        .unwrap()
        .unwrap();
    let class = n4_btn.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("btn-olive"),
        "selected level N4 must have btn-olive; got: {class}"
    );
}

#[wasm_bindgen_test]
async fn level_selector_unselected_is_default() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        use origa::domain::JapaneseLevel;
        let levels = vec![JapaneseLevel::N5, JapaneseLevel::N4];
        let selected = RwSignal::new(JapaneseLevel::N4);
        view! {
            <LevelSelector
                levels=levels
                selected_level=selected
                on_select=Callback::new(|_| ())
                test_id_prefix=Signal::derive(|| "ls".to_string())
            />
        }
        .into_any()
    });
    tick().await;

    let n5_btn = wrapper
        .query_selector("[data-testid=\"ls-n5\"]")
        .unwrap()
        .unwrap();
    let class = n5_btn.get_attribute("class").unwrap_or_default();
    assert!(
        !class.contains("btn-olive"),
        "unselected level N5 must NOT have btn-olive; got: {class}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// WordTranslations
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn word_translations_renders_flow_text() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <WordTranslations
                translations=Signal::derive(|| vec!["кошка".to_string()])
                test_id="wt1"
            />
        }
        .into_any()
    });
    tick().await;

    let items = wrapper
        .query_selector_all("[data-testid=\"wt1\"] li")
        .unwrap()
        .length();
    assert_eq!(
        items, 0,
        "translations must not render as list items; got: {items}"
    );
    let text = wrapper
        .query_selector("[data-testid=\"wt1\"] .word-translations-text")
        .unwrap()
        .expect("flow text element must exist")
        .text_content()
        .unwrap_or_default();
    assert_eq!(text, "кошка");
}

#[wasm_bindgen_test]
async fn word_translations_multiple_joined_by_comma() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <WordTranslations
                translations=Signal::derive(|| vec![
                    "тихий".to_string(),
                    "спокойный".to_string(),
                    "мирный".to_string(),
                ])
                test_id="wt2"
            />
        }
        .into_any()
    });
    tick().await;

    let items = wrapper
        .query_selector_all("[data-testid=\"wt2\"] li")
        .unwrap()
        .length();
    assert_eq!(
        items, 0,
        "translations must form one flow text, not a list; got: {items}"
    );
    let text = wrapper
        .query_selector("[data-testid=\"wt2\"] .word-translations-text")
        .unwrap()
        .expect("flow text element must exist")
        .text_content()
        .unwrap_or_default();
    assert_eq!(text, "тихий, спокойный, мирный");
}

/// Word-detail surface (uwuwu#920): the detail page mounts
/// `WordTranslations` with `description=None` and no cap — a long list
/// must render every translation as one flow text. Pins the uncapped
/// side of the detail contract at the component seam the page uses.
#[wasm_bindgen_test]
async fn word_translations_long_list_without_description_renders_all_as_flow() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <WordTranslations
                translations=Signal::derive(|| vec![
                    "земля".to_string(),
                    "почва".to_string(),
                    "суша".to_string(),
                    "материк".to_string(),
                    "место".to_string(),
                    "локация".to_string(),
                    "основание".to_string(),
                    "база".to_string(),
                ])
                description=Signal::derive(|| None::<String>)
                test_id="wt5"
            />
        }
        .into_any()
    });
    tick().await;

    let items = wrapper
        .query_selector_all("[data-testid=\"wt5\"] li")
        .unwrap()
        .length();
    assert_eq!(
        items, 0,
        "detail translations must form one flow text, not a list; got: {items}"
    );
    let text = wrapper
        .query_selector("[data-testid=\"wt5\"] .word-translations-text")
        .unwrap()
        .expect("flow text element must exist")
        .text_content()
        .unwrap_or_default();
    assert_eq!(
        text, "земля, почва, суша, материк, место, локация, основание, база",
        "detail surface is uncapped: all eight senses render"
    );
    let desc = wrapper.query_selector("[data-testid=\"wt5\"] .word-translations-desc");
    assert!(
        desc.is_ok_and(|e| e.is_none()),
        "description=None must not render a description block"
    );
}

#[wasm_bindgen_test]
async fn word_translations_description_shown() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <WordTranslations
                translations=Signal::derive(|| vec!["тест".to_string()])
                description=Signal::derive(|| Some("a description".to_string()))
                test_id="wt3"
            />
        }
        .into_any()
    });
    tick().await;

    let desc = wrapper.query_selector("[data-testid=\"wt3\"] .word-translations-desc");
    assert!(
        desc.is_ok_and(|e| e.is_some()),
        "description must be rendered when present"
    );
}

#[wasm_bindgen_test]
async fn word_translations_no_description_hidden() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <WordTranslations
                translations=Signal::derive(|| vec!["тест".to_string()])
                description=Signal::derive(|| None::<String>)
                test_id="wt4"
            />
        }
        .into_any()
    });
    tick().await;

    let desc = wrapper.query_selector("[data-testid=\"wt4\"] .word-translations-desc");
    assert!(
        desc.is_ok_and(|e| e.is_none()),
        "description must NOT be rendered when absent"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Locale switching (KO/VI)
// ═══════════════════════════════════════════════════════════════════════

/// KO/VI locales must render their own translations (regression guard for
/// the locale wiring: build.rs locales + i18n context + td_string keys).
#[wasm_bindgen_test]
async fn i18n_locale_switch_renders_korean_and_vietnamese() {
    use crate::i18n::td_string;

    let wrapper = create_wrapper();
    // The context is cloned out of the mount closure; I18nContext is a
    // signal handle and stays usable after the initial render.
    let i18n_cell = std::rc::Rc::new(std::cell::RefCell::new(
        Option::<leptos_i18n::I18nContext<Locale>>::None,
    ));
    let cell_for_mount = std::rc::Rc::clone(&i18n_cell);
    mount_to_wrapper(&wrapper, move || {
        provide_i18n();
        let i18n = crate::i18n::use_i18n();
        *cell_for_mount.borrow_mut() = Some(i18n);
        view! {
            <span data-testid="i18n-cancel">
                {move || td_string!(i18n.get_locale(), common.cancel)}
            </span>
        }
        .into_any()
    });
    tick().await;

    let cell_text = |expected: &str| {
        let text = wrapper
            .query_selector("[data-testid=\"i18n-cancel\"]")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap_or_default();
        assert_eq!(text, expected);
    };

    let i18n = (*i18n_cell.borrow()).expect("i18n context must be captured during mount");
    i18n.set_locale(Locale::ko);
    tick().await;
    cell_text("취소");

    i18n.set_locale(Locale::vi);
    tick().await;
    cell_text("Hủy");

    i18n.set_locale(Locale::en);
    tick().await;
    cell_text("Cancel");
}

// ═══════════════════════════════════════════════════════════════════════
// TranslatorText — popup surface gate and quick-add button (#528+, uwuwu#938)
// ═══════════════════════════════════════════════════════════════════════

mod translator_popup_gate {
    use super::*;
    use crate::test_support::{
        mount_with_router_and_stores, require_dead_trailbase, require_tokenizer_or_skip, test_user,
    };

    /// Offline precomputed entry: 魚 (Noun, vocabulary word) + が
    /// (Particle with a verified article) — the two sides of the popup
    /// quick-add gate in one string.
    fn install_entry() {
        use origa::domain::{
            PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
        };
        install_precomputed_entry(
            "魚が",
            PrecomputedEntry {
                furigana_spans: vec![],
                tokens: vec![
                    PrecomputedToken {
                        surface: "魚".to_string(),
                        base: "魚".to_string(),
                        reading: "さかな".to_string(),
                        pos: PartOfSpeech::Noun,
                    },
                    PrecomputedToken {
                        surface: "が".to_string(),
                        base: "が".to_string(),
                        reading: "が".to_string(),
                        pos: PartOfSpeech::Particle,
                    },
                ],
            },
        );
    }

    async fn wait_for_selector(wrapper: &web_sys::Element, selector: &str) {
        for _ in 0..10 {
            tick().await;
            if wrapper.query_selector(selector).unwrap().is_some() {
                return;
            }
            crate::utils::yield_to_browser().await;
        }
        panic!("translator selector did not render: {selector}");
    }

    async fn wait_for_tokens(wrapper: &web_sys::Element) {
        wait_for_selector(wrapper, ".token-surface").await;
    }

    async fn open_popup(wrapper: &web_sys::Element, surface: &str) {
        use wasm_bindgen::JsCast;
        let tokens = wrapper.query_selector_all(".token-surface").unwrap();
        for i in 0..tokens.length() {
            let el = tokens.get(i).expect("token element");
            if el
                .text_content()
                .as_deref()
                .is_some_and(|t| t.contains(surface))
                && let Some(html_el) = el.dyn_ref::<web_sys::HtmlElement>()
            {
                html_el.click();
                tick().await;
                return;
            }
        }
        panic!("token surface not found: {surface}");
    }

    /// Settles the quick-add button while a popup is mounted.
    /// `Some(true)` = the action is offered (enabled button);
    /// `Some(false)` = the action is absent — word in deck (InDeck),
    /// non-candidate, no repository, or an unfinished use case (Adding);
    /// `None` = inconclusive — the popup went away, the read is still
    /// pending (Checking), or the button never left that row in time.
    /// Callers that need the deck-membership verdict must first settle
    /// the popup's `data-deck-state` rather than read absence alone.
    async fn wait_add_button_offer(wrapper: &web_sys::Element) -> Option<bool> {
        // The absence verdict is only meaningful with the popup on screen:
        // without this gate "no button yet" reads as "no button ever".
        let mut mounted = false;
        for _ in 0..20 {
            tick().await;
            if wrapper.query_selector(".token-popup").unwrap().is_some() {
                mounted = true;
                break;
            }
        }
        if !mounted {
            return None;
        }
        for _ in 0..40 {
            tick().await;
            crate::utils::yield_to_browser().await;
            wrapper.query_selector(".token-popup").unwrap()?;
            let btn = wrapper
                .query_selector("[data-testid=\"token-popup-add-word\"]")
                .unwrap();
            match btn {
                None => return Some(false),
                Some(el) if !el.has_attribute("disabled") => return Some(true),
                Some(_) => {},
            }
        }
        None
    }

    /// Reopens the popup on a token, closing it first only when it is
    /// open, then verifies it is mounted before returning.
    async fn reopen_popup(wrapper: &web_sys::Element, surface: &str) {
        if wrapper.query_selector(".token-popup").unwrap().is_some() {
            open_popup(wrapper, surface).await;
            for _ in 0..20 {
                tick().await;
                if wrapper.query_selector(".token-popup").unwrap().is_none() {
                    break;
                }
            }
        }
        open_popup(wrapper, surface).await;
        for _ in 0..20 {
            tick().await;
            crate::utils::yield_to_browser().await;
            if wrapper.query_selector(".token-popup").unwrap().is_some() {
                return;
            }
        }
        panic!("popup did not reopen on {surface}");
    }

    /// Waits until a quick-add use case started from this popup has
    /// returned, then reports the popup's `data-deck-state`. A fresh
    /// popup read can report InDeck while the click's push is still
    /// pending — only `data-add-settled` marks the return (uwuwu#1799).
    /// `None` means the return was never observed: a state read without
    /// that flag is not a completed use case and must never pass an
    /// assertion about the BDD step "use case returned success".
    async fn settled_deck_state(wrapper: &web_sys::Element) -> Option<String> {
        for _ in 0..400 {
            tick().await;
            crate::utils::yield_to_browser().await;
            let Some(popup) = wrapper.query_selector(".token-popup").unwrap() else {
                continue;
            };
            let settled = popup.get_attribute("data-add-settled").unwrap_or_default();
            if settled != "true" {
                continue;
            }
            // The two attributes are batched in one reactive write;
            // re-read the state to avoid a stale DOM snapshot between
            // attribute reads.
            for _ in 0..20 {
                let state = popup.get_attribute("data-deck-state").unwrap_or_default();
                if state != "adding" {
                    return Some(state);
                }
                tick().await;
            }
            return None;
        }
        None
    }

    /// The reported bug (#1799): a word already in the deck still offers
    /// the quick-add button. Seed the repository with 魚, not just the
    /// AuthStore snapshot, so the gate must read the real deck.
    #[wasm_bindgen_test]
    async fn quick_add_hidden_for_word_already_in_deck() {
        use crate::repository::HybridUserRepository;
        use crate::test_support::{install_session_for_user, vocabulary_study_card};
        use origa::traits::UserRepository;

        install_test_vocabulary();
        install_entry();
        let mut user = test_user("deck-word");
        let seeded = vocabulary_study_card("魚");
        user.create_card(seeded.card().clone())
            .expect("seed vocabulary card");
        let repo = HybridUserRepository::new();
        repo.save(&user).await.expect("seed user in repository");
        let _session = install_session_for_user(&user);
        let wrapper = create_wrapper();
        let _mount = mount_with_router_and_stores(&wrapper, Some(user), || {
            view! {
                <TranslatorText
                    text="魚が"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;
        open_popup(&wrapper, "魚").await;
        let offered = wait_add_button_offer(&wrapper).await;
        assert_eq!(
            offered,
            Some(false),
            "word already in deck must not show quick-add"
        );
    }

    /// A session whose user record is not in the repository still offers
    /// quick-add. The deck read falls back to OutOfDeck on a missing user;
    /// hiding the button here would block a fresh profile before its first
    /// save (uwuwu#1799 interaction states).
    #[wasm_bindgen_test]
    async fn quick_add_offered_when_repository_has_no_user() {
        use crate::repository::HybridUserRepository;
        use crate::test_support::install_session_for_user;
        use origa::traits::UserRepository;

        install_test_vocabulary();
        install_entry();
        let user = test_user("no-repository-user");
        let _session = install_session_for_user(&user);
        // AuthStore carries the user; the repository has no record for it.
        let repo = HybridUserRepository::new();
        assert!(
            repo.get_current_user().await.expect("read user").is_none(),
            "precondition: the session has no saved user"
        );
        let wrapper = create_wrapper();
        let _mount = mount_with_router_and_stores(&wrapper, Some(user), || {
            view! {
                <TranslatorText
                    text="魚が"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;
        open_popup(&wrapper, "魚").await;
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(true),
            "no saved user must not hide the quick-add action"
        );
    }

    /// The deck read reserves the action row: on open the button is in
    /// the DOM, disabled and hidden, so the report line does not shift.
    /// The DOM is read right after the click, before yielding to the
    /// browser — the resolved states remove the button entirely.
    #[wasm_bindgen_test]
    async fn quick_add_checking_row_reserves_space_without_offer() {
        install_test_vocabulary();
        install_entry();
        let wrapper = create_wrapper();
        let _mount =
            mount_with_router_and_stores(&wrapper, Some(test_user("checking-row")), || {
                view! {
                    <TranslatorText
                        text="魚が"
                        native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                    />
                }
                .into_any()
            });
        wait_for_tokens(&wrapper).await;
        open_popup(&wrapper, "魚").await;
        let popup = wrapper
            .query_selector(".token-popup")
            .unwrap()
            .expect("popup mounted on the token click");
        assert_eq!(
            popup.get_attribute("data-deck-state").as_deref(),
            Some("checking"),
            "the deck read must start in Checking"
        );
        let button = popup
            .query_selector("[data-testid=\"token-popup-add-word\"]")
            .unwrap()
            .expect("the action row is reserved while checking");
        assert!(
            button.has_attribute("disabled"),
            "the checking button must not be clickable"
        );
        assert_eq!(
            button.get_attribute("style").as_deref(),
            Some("visibility: hidden"),
            "the checking button must not flash before the deck read"
        );
        let separator = popup
            .query_selector(".token-popup-report-sep")
            .unwrap()
            .expect("the action row separator is reserved while checking");
        assert_eq!(
            separator.get_attribute("style").as_deref(),
            Some("visibility: hidden"),
            "the checking separator must not show before the deck read"
        );
    }

    /// Vocabulary creation persists where the gate reads (uwuwu#1799
    /// follow-up, decomposed): `from_text` produces a card for a fixture
    /// word, the local repository write lands, and the fresh read the
    /// gate uses knows the word. This is the domain+repository half of
    /// the chain; the click half (through `add_word_to_deck`) is
    /// `quick_add_button_click_hides_the_action`. The remote push is out
    /// of scope here (no backend in this harness; save_sync is
    /// local-first by contract).
    #[wasm_bindgen_test]
    async fn from_text_card_is_visible_to_deck_gate_read() {
        use crate::repository::HybridUserRepository;
        use crate::test_support::install_session_for_user;
        use origa::domain::Card;
        use origa::traits::UserRepository;

        install_test_vocabulary();
        install_entry();
        // The creation path tokenizes on the domain side; a runner that
        // cannot provide the tokenizer dictionary cannot observe it.
        if !require_tokenizer_or_skip("wasm creation test").await {
            return;
        }
        let user = test_user("quick-add-create");
        let repo = HybridUserRepository::new();
        repo.save(&user).await.expect("seed user");
        let _session = install_session_for_user(&user);

        // Baseline: the fixture word starts out of the deck.
        assert!(
            !repo
                .get_current_user()
                .await
                .expect("current user")
                .expect("user exists")
                .is_word_known("魚")
                .is_known,
            "fixture word must start out of the deck"
        );
        let from_text =
            origa::domain::VocabularyCard::from_text("魚", &origa::domain::NativeLanguage::Russian);
        assert!(
            !from_text.cards.is_empty(),
            "browser from_text must produce a card for the fixture word, skipped: {:?}",
            from_text.skipped_no_translation
        );
        let mut current = repo
            .get_current_user()
            .await
            .expect("current user")
            .expect("user exists");
        for vocab in from_text.cards {
            current
                .create_card(Card::Vocabulary(vocab))
                .expect("create_card on a fresh user");
        }
        repo.save(&current).await.expect("local save");
        let stored = repo
            .get_current_user()
            .await
            .expect("current user")
            .expect("user exists");
        assert!(
            stored.is_word_known("魚").is_known,
            "the created card must be visible through the repository read the gate uses"
        );
    }

    /// The UI half of the chain, through `add_word_to_deck`: clicking
    /// the offered button runs the use case — its card becomes readable
    /// from the repository the gate reads — and the popup closes;
    /// reopening the popup on the same token in the same session does
    /// not offer the action again. A click that creates no card fails
    /// the repository poll below; a reopen that fails to mount the
    /// popup panics in `reopen_popup` — neither link can pass vacuously.
    #[wasm_bindgen_test]
    async fn quick_add_button_click_hides_the_action() {
        use crate::repository::HybridUserRepository;
        use crate::test_support::install_session_for_user;
        use origa::traits::UserRepository;
        use wasm_bindgen::JsCast;

        install_test_vocabulary();
        install_entry();
        require_dead_trailbase().await;
        if !require_tokenizer_or_skip("wasm click test").await {
            return;
        }
        let user = test_user("quick-add-click");
        let repo = HybridUserRepository::new();
        repo.save(&user).await.expect("seed user");
        let _session = install_session_for_user(&user);
        let wrapper = create_wrapper();
        let _mount = mount_with_router_and_stores(&wrapper, Some(user), || {
            view! {
                <TranslatorText
                    text="魚が"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;
        open_popup(&wrapper, "魚").await;
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(true),
            "out-of-deck word must offer quick-add"
        );
        let btn = wrapper
            .query_selector("[data-testid=\"token-popup-add-word\"]")
            .unwrap()
            .expect("offered add button");
        btn.dyn_ref::<web_sys::HtmlElement>()
            .expect("button element")
            .click();
        // The callback closes the popup right away (the report-button
        // pattern); the use case runs in spawn_local.
        for _ in 0..40 {
            tick().await;
            crate::utils::yield_to_browser().await;
            if wrapper.query_selector(".token-popup").unwrap().is_none() {
                break;
            }
        }
        assert!(
            wrapper.query_selector(".token-popup").unwrap().is_none(),
            "the callback must close the popup"
        );
        // Card readability only proves the local write: save_sync writes
        // before the remote push. The use case is complete when
        // `data-add-settled` flips; the assertion below checks that flag.
        let mut created = false;
        for _ in 0..200 {
            tick().await;
            crate::utils::yield_to_browser().await;
            if repo
                .get_current_user()
                .await
                .expect("current user")
                .expect("user exists")
                .is_word_known("魚")
                .is_known
            {
                created = true;
                break;
            }
        }
        assert!(
            created,
            "the click must create the card in the repository the gate reads"
        );
        reopen_popup(&wrapper, "魚").await;
        // Card readability proves the local write, not that the use case
        // returned: save_sync writes locally before the push, and the
        // deck state stays `Adding` until the whole flow settles. Only
        // the resolved `in-deck` state proves the BDD step "use case
        // returned success → no action", and it fails a mutant whose
        // completion handler restores `OutOfDeck`.
        assert_eq!(
            settled_deck_state(&wrapper).await,
            Some(String::from("in-deck")),
            "the use case must return and the reopened popup must show InDeck"
        );
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(false),
            "the same session must not re-offer quick-add for the added word"
        );
    }

    /// A card written to the repository after mount (another surface in
    /// the same session, or this button) hides the quick-add action on the
    /// next open. No AuthStore refresh is involved (uwuwu#1799).
    #[wasm_bindgen_test]
    async fn quick_add_hides_after_card_written_during_session() {
        use crate::repository::HybridUserRepository;
        use crate::test_support::{install_session_for_user, vocabulary_study_card};
        use origa::traits::UserRepository;

        install_test_vocabulary();
        install_entry();
        let user = test_user("session-add");
        let repo = HybridUserRepository::new();
        repo.save(&user).await.expect("seed user");
        let _session = install_session_for_user(&user);
        let wrapper = create_wrapper();
        let _mount = mount_with_router_and_stores(&wrapper, Some(user.clone()), || {
            view! {
                <TranslatorText
                    text="魚が"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;
        open_popup(&wrapper, "魚").await;
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(true),
            "control: the action is offered before the write"
        );

        let mut stored = repo
            .get_current_user()
            .await
            .expect("read user")
            .expect("stored user");
        let card = vocabulary_study_card("魚");
        stored.create_card(card.card().clone()).expect("write card");
        repo.save(&stored).await.expect("persist card");

        reopen_popup(&wrapper, "魚").await;
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(false),
            "card written in the session hides quick-add on reopen"
        );
    }

    /// Removing a card in the same session brings the action back: the
    /// gate reads the repository, not the login-time AuthStore snapshot.
    #[wasm_bindgen_test]
    async fn quick_add_returns_after_card_removed_during_session() {
        use crate::repository::HybridUserRepository;
        use crate::test_support::{install_session_for_user, vocabulary_study_card};
        use origa::traits::UserRepository;

        install_test_vocabulary();
        install_entry();
        let mut user = test_user("session-remove");
        let seeded = vocabulary_study_card("魚");
        user.create_card(seeded.card().clone()).expect("seed card");
        let repo = HybridUserRepository::new();
        repo.save(&user).await.expect("seed user in repository");
        let _session = install_session_for_user(&user);
        let wrapper = create_wrapper();
        let _mount = mount_with_router_and_stores(&wrapper, Some(user), || {
            view! {
                <TranslatorText
                    text="魚が"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;
        open_popup(&wrapper, "魚").await;
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(false),
            "control: the action is hidden while the card is in the deck"
        );

        let mut stored = repo
            .get_current_user()
            .await
            .expect("read user")
            .expect("stored user");
        let card_id = *stored
            .knowledge_set()
            .study_cards()
            .keys()
            .next()
            .expect("seeded card id");
        stored.delete_card(card_id).expect("delete card");
        repo.save(&stored).await.expect("persist removal");

        reopen_popup(&wrapper, "魚").await;
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(true),
            "card removed in the session brings quick-add back"
        );
    }

    /// Without the repository context (isolated mount) the add button is
    /// absent — the FeedbackContext pattern: no shell, no action buttons.
    #[wasm_bindgen_test]
    async fn quick_add_absent_without_repository_context() {
        install_test_vocabulary();
        install_entry();
        let wrapper = create_wrapper();
        // Disposable: TranslatorText installs document click/keydown
        // listeners — a leak mount would leave them firing in later tests.
        let _mount = mount_disposable(&wrapper, || {
            provide_i18n();
            view! {
                <TranslatorText
                    text="魚が"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;
        open_popup(&wrapper, "魚").await;

        let btn = wrapper.query_selector("[data-testid=\"token-popup-add-word\"]");
        assert!(
            btn.unwrap().is_none(),
            "no repository context → no quick-add button"
        );
    }

    /// With the repository context the button renders for a vocabulary
    /// token (Noun) — and NOT for a particle, even when its dictionary
    /// article makes the token clickable: pos.is_vocabulary_word() is the
    /// quick-add gate.
    #[wasm_bindgen_test]
    async fn quick_add_renders_for_vocabulary_token_only() {
        install_test_vocabulary();
        install_entry();
        let wrapper = create_wrapper();
        // Disposable mount: the handle must stay alive through the
        // assertions — dropping it unmounts the router tree immediately.
        let _mount = mount_with_router_and_stores(&wrapper, Some(test_user("quickadd")), || {
            view! {
                <TranslatorText
                    text="魚が"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;

        // Vocabulary token (Noun 魚): the action settles as offered after
        // the async deck read, not as the hidden checking row.
        open_popup(&wrapper, "魚").await;
        let popup = wrapper.query_selector(".token-popup").unwrap();
        assert!(popup.is_some(), "popup opened after the token click");
        assert_eq!(
            wait_add_button_offer(&wrapper).await,
            Some(true),
            "vocabulary token shows the quick-add button"
        );

        // Particle が has a verified article: it is clickable and opens the
        // popup, but the quick-add button stays gated by the vocabulary POS.
        let surfaces = wrapper.query_selector_all(".token-surface").unwrap();
        assert_eq!(surfaces.length(), 2, "noun and particle are clickable");
        open_popup(&wrapper, "が").await;
        let popup = wrapper
            .query_selector(".token-popup")
            .unwrap()
            .expect("particle popup opened after the click");
        assert!(
            popup
                .query_selector(".token-popup-reading")
                .unwrap()
                .is_none(),
            "kana particle does not repeat its surface as a reading line"
        );
        assert!(
            popup
                .text_content()
                .as_deref()
                .is_some_and(|t| t.contains("частица, указывающая на подлежащее")),
            "particle popup renders its dictionary article"
        );
        let grammar_btn = wrapper
            .query_selector("[data-testid=\"token-popup-add-word\"]")
            .unwrap();
        assert!(
            grammar_btn.is_none(),
            "particle never shows the quick-add button"
        );
    }

    /// The surface whitelist must also hold in the DOM: in one mount the
    /// verified `よ` opens its popup while the `な` homonym — same POS, same
    /// article-bearing fixture — stays plain. The positive half is the
    /// control that the vocabulary really resolved in this test.
    #[wasm_bindgen_test]
    async fn homonym_particle_stays_plain_in_dom() {
        use wasm_bindgen::JsCast;
        install_test_vocabulary();
        install_particle_gate_entry();
        let wrapper = create_wrapper();
        let _mount = mount_disposable(&wrapper, || {
            provide_i18n();
            view! {
                <TranslatorText
                    text="なよ"
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_tokens(&wrapper).await;
        wait_for_selector(&wrapper, ".token-plain").await;

        let surfaces = wrapper.query_selector_all(".token-surface").unwrap();
        assert_eq!(
            surfaces.length(),
            1,
            "only the verified particle is clickable"
        );
        assert_eq!(
            surfaces.get(0).unwrap().text_content().as_deref(),
            Some("よ"),
            "the clickable surface is よ"
        );
        let plains = wrapper.query_selector_all(".token-plain").unwrap();
        assert_eq!(plains.length(), 1, "only the homonym is plain");
        assert_eq!(
            plains.get(0).unwrap().text_content().as_deref(),
            Some("な"),
            "the plain surface is the homonym な"
        );

        // Positive control: the verified surface's article resolves and
        // renders — a green negative assert cannot come from missing data.
        let verified = surfaces
            .get(0)
            .unwrap()
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("clickable surface is an HtmlElement")
            .clone();
        verified.click();
        tick().await;
        let popup = wrapper
            .query_selector(".token-popup")
            .unwrap()
            .expect("verified particle popup opened");
        assert!(
            popup
                .text_content()
                .as_deref()
                .is_some_and(|t| t.contains("частица, обозначающая вопрос или подтверждение")),
            "verified particle popup renders its dictionary article"
        );

        verified.click();
        tick().await;
        assert!(
            wrapper.query_selector(".token-popup").unwrap().is_none(),
            "second click closes the popup"
        );

        let plain = plains
            .get(0)
            .unwrap()
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("plain token is an HtmlElement")
            .clone();
        plain.click();
        tick().await;
        assert!(
            wrapper.query_selector(".token-popup").unwrap().is_none(),
            "clicking a plain homonym opens no popup"
        );
    }
}

/// DOM pins for the verified common word surface gate live in their own
/// file. The module is declared here, not in `ui_components/mod.rs`: that
/// file is a capture input of the store-screenshot gate, a test file is not.
#[path = "component_token_surface_wasm_tests.rs"]
mod token_surface;
