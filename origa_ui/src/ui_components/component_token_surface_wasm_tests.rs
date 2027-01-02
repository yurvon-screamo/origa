//! DOM pins for the token-surface gate of `TranslatorText` (uwuwu#2865).
//!
//! SudachiDict tags ordinary words as proper nouns; the owner ruling for
//! names (uwuwu#2552) rendered them plain. `token_has_popup` lets exactly
//! the verified surfaces with a translation open a popup. The domain pins
//! live in `origa`; these tests hold the contract in the DOM: which class
//! a token gets and what a click on it yields.
//!
//! Run locally:
//! ```bash
//! wasm-pack test --headless --chrome origa_ui --features csr -- component_token_surface_wasm_tests
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used)] // WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::test_support::{create_wrapper, mount_disposable, provide_i18n};
use crate::ui_components::TranslatorText;

use super::install_test_vocabulary;

wasm_bindgen_test_configure!(run_in_browser);

const TEST_TEXT: &str = "名古屋ロールケーキあいかわらず";
const GLOSS: &str = "по-прежнему, как и прежде";

/// One mount, three tokens on the production tokenize → lookup → render
/// path, all tagged `ProperNoun` by the precomputed entry:
///
/// - `あいかわらず` — verified surface with a dictionary article: clickable;
/// - `名古屋` — a real name with a same-fixture article: plain (the name
///   must not borrow the popup rule);
/// - `ロールケーキ` — verified surface without an article in this fixture:
///   plain (the listing alone does not open an empty popup).
fn mount_gate_text() -> (web_sys::Element, impl Sized) {
    use origa::domain::{
        PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
    };

    install_test_vocabulary();
    install_precomputed_entry(
        TEST_TEXT,
        PrecomputedEntry {
            furigana_spans: vec![],
            tokens: ["名古屋", "ロールケーキ", "あいかわらず"]
                .into_iter()
                .map(|surface| PrecomputedToken {
                    surface: surface.to_string(),
                    base: surface.to_string(),
                    reading: surface.to_string(),
                    pos: PartOfSpeech::ProperNoun,
                })
                .collect(),
        },
    );

    let wrapper = create_wrapper();
    let _mount = mount_disposable(&wrapper, || {
        provide_i18n();
        view! {
            <TranslatorText
                text=TEST_TEXT
                native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
            />
        }
        .into_any()
    });
    (wrapper, _mount)
}

fn texts(wrapper: &web_sys::Element, selector: &str) -> Vec<String> {
    let nodes = wrapper.query_selector_all(selector).unwrap();
    (0..nodes.length())
        .map(|i| nodes.item(i).unwrap().text_content().unwrap_or_default())
        .collect()
}

async fn wait_for_selector(wrapper: &web_sys::Element, selector: &str) {
    for _ in 0..10 {
        tick().await;
        if wrapper.query_selector(selector).unwrap().is_some() {
            return;
        }
        crate::utils::yield_to_browser().await;
    }
    panic!(
        "translator selector did not render: {selector}; DOM: {}",
        wrapper.inner_html()
    );
}

/// The clickable surface carries its own class and nothing else does: a
/// name and an article-less verified surface both stay `token-plain`.
#[wasm_bindgen_test]
async fn only_verified_surface_with_article_is_clickable_in_dom() {
    // Arrange
    let (wrapper, _mount) = mount_gate_text();

    // Act
    wait_for_selector(&wrapper, ".token-surface").await;
    for _ in 0..10 {
        tick().await;
        if wrapper.query_selector_all(".token-plain").unwrap().length() == 2 {
            break;
        }
        crate::utils::yield_to_browser().await;
    }

    // Assert
    assert_eq!(
        texts(&wrapper, ".token-surface"),
        vec!["あいかわらず".to_string()],
        "only the verified surface with an article is clickable"
    );
    assert_eq!(
        texts(&wrapper, ".token-word"),
        vec!["あいかわらず".to_string()],
        "the clickable token is wrapped in .token-word"
    );
    let plains = texts(&wrapper, ".token-plain");
    assert_eq!(plains.len(), 2, "name and article-less surface stay plain");
    assert!(
        plains.iter().any(|t| t.contains("名古屋")),
        "the real name stays plain, got {plains:?}"
    );
    assert!(
        plains.iter().any(|t| t.contains("ロールケーキ")),
        "the verified surface without an article stays plain, got {plains:?}"
    );
}

/// uwuwu#3590 mechanism 2, render level: in `い、いるのか！？相手` the
/// punctuation tokens (`、` `！` `？`) must ride on the previous token's
/// surface instead of rendering as their own breakable units — at any
/// container width. Pre-fix, a lone `？` could start a visual line on a
/// narrow card. Tokens ride the production precompute path (the same
/// entry shape phrase cards consume), so no tokenizer dictionary is
/// needed. Removing the glue in `TranslatorText` turns this red: a span
/// then reads exactly "！" or "？".
#[wasm_bindgen_test]
async fn trailing_punctuation_rides_the_previous_token_at_any_width() {
    use origa::domain::{
        PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
    };

    const TEXT: &str = "い、いるのか！？相手";
    install_precomputed_entry(
        TEXT,
        PrecomputedEntry {
            furigana_spans: vec![],
            tokens: [
                ("い", PartOfSpeech::Interjection),
                ("、", PartOfSpeech::Symbol),
                ("いるのか", PartOfSpeech::Verb),
                ("！", PartOfSpeech::Symbol),
                ("？", PartOfSpeech::Symbol),
                ("相手", PartOfSpeech::Noun),
            ]
            .into_iter()
            .map(|(surface, pos)| PrecomputedToken {
                surface: surface.to_string(),
                base: surface.to_string(),
                reading: surface.to_string(),
                pos,
            })
            .collect(),
        },
    );

    for width in [1280_u32, 360_u32, 96_u32] {
        let wrapper = create_wrapper();
        wrapper
            .set_attribute("style", &format!("width: {width}px"))
            .expect("wrapper width");
        let _mount = mount_disposable(&wrapper, || {
            provide_i18n();
            view! {
                <TranslatorText
                    text=TEXT
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_selector(&wrapper, ".token-plain").await;

        let rows: Vec<(String, f64)> = {
            let nodes = wrapper
                .query_selector_all(".token-plain, .token-word")
                .expect("token spans");
            (0..nodes.length())
                .filter_map(|i| nodes.item(i))
                .map(|node| {
                    let top = node
                        .dyn_ref::<web_sys::Element>()
                        .map(|el| el.get_bounding_client_rect().top())
                        .unwrap_or(0.0);
                    (node.text_content().unwrap_or_default(), top)
                })
                .collect()
        };
        assert!(
            !rows
                .iter()
                .any(|(t, _)| matches!(t.trim(), "、" | "！" | "？" | "！？")),
            "width {width}: punctuation token rendered as its own unit: {rows:?}"
        );
        assert!(
            rows.iter().any(|(t, _)| t.ends_with("！？")),
            "width {width}: trailing punctuation glued onto previous token: {rows:?}"
        );
        if width == 96 {
            // Non-vacuous wrap control: at this width the phrase must
            // actually break across lines, or the line-start check
            // below proves nothing.
            assert!(
                rows.iter().any(|(_, top)| *top != rows[0].1),
                "width {width}: phrase did not wrap, line-start check is vacuous: {rows:?}"
            );
        }
        for pair in rows.windows(2) {
            let text = pair[1].0.trim_start();
            if text.starts_with(['！', '？', '、', '。']) {
                assert_eq!(
                    pair[1].1, pair[0].1,
                    "width {width}: a line starts with punctuation: {rows:?}"
                );
            }
        }
    }
    // Plain-branch pin (round 4): every content token of the owner
    // phrase is a vocabulary POS, so it renders through the clickable
    // branch. The plain branch (`token-plain`) needs its own token in
    // front of the marks: `お` is a Prefix, which never opens a popup.
    // Reverting the plain branch to the raw surface (the `fe56fdb62`
    // fix undone: `{surface_view}` -> `{surface}` in the token-plain
    // span) drops `！？` from its span and turns this red.
    const PLAIN_TEXT: &str = "お！？相手";
    install_precomputed_entry(
        PLAIN_TEXT,
        PrecomputedEntry {
            furigana_spans: vec![],
            tokens: [
                ("お", PartOfSpeech::Prefix),
                ("！", PartOfSpeech::Symbol),
                ("？", PartOfSpeech::Symbol),
                ("相手", PartOfSpeech::Noun),
            ]
            .into_iter()
            .map(|(surface, pos)| PrecomputedToken {
                surface: surface.to_string(),
                base: surface.to_string(),
                reading: surface.to_string(),
                pos,
            })
            .collect(),
        },
    );
    for width in [360_u32, 48_u32] {
        let wrapper = create_wrapper();
        wrapper
            .set_attribute("style", &format!("width: {width}px"))
            .expect("wrapper width");
        let _mount = mount_disposable(&wrapper, || {
            provide_i18n();
            view! {
                <TranslatorText
                    text=PLAIN_TEXT
                    native_language=Signal::derive(|| origa::domain::NativeLanguage::Russian)
                />
            }
            .into_any()
        });
        wait_for_selector(&wrapper, ".token-plain").await;

        let plain_texts = texts(&wrapper, ".token-plain");
        // Positive control: the plain branch really rendered (`お` is
        // plain) and the clickable branch rendered too (`相手`).
        assert!(
            plain_texts.iter().any(|t| t.starts_with('お')),
            "width {width}: plain prefix token rendered plain: {plain_texts:?}"
        );
        assert!(
            !texts(&wrapper, ".token-word")
                .iter()
                .any(|t| t.starts_with('お')),
            "width {width}: prefix token must not be clickable: {plain_texts:?}"
        );
        let rows: Vec<(String, f64)> = {
            let nodes = wrapper
                .query_selector_all(".token-plain, .token-word")
                .expect("token spans");
            (0..nodes.length())
                .filter_map(|i| nodes.item(i))
                .map(|node| {
                    let top = node
                        .dyn_ref::<web_sys::Element>()
                        .map(|el| el.get_bounding_client_rect().top())
                        .unwrap_or(0.0);
                    (node.text_content().unwrap_or_default(), top)
                })
                .collect()
        };
        assert!(
            rows.iter().any(|(t, _)| t.trim() == "お！？"),
            "width {width}: plain token surface carries the glued marks: {rows:?}"
        );
        assert!(
            !rows
                .iter()
                .any(|(t, _)| matches!(t.trim(), "！" | "？" | "！？")),
            "width {width}: punctuation token rendered as its own unit: {rows:?}"
        );
        if width == 48 {
            assert!(
                rows.iter().any(|(_, top)| *top != rows[0].1),
                "width {width}: phrase did not wrap, line-start check is vacuous: {rows:?}"
            );
        }
        for pair in rows.windows(2) {
            let text = pair[1].0.trim_start();
            if text.starts_with(['！', '？', '、', '。']) {
                assert_eq!(
                    pair[1].1, pair[0].1,
                    "width {width}: a line starts with punctuation: {rows:?}"
                );
            }
        }
    }
}

/// Positive control: a click on the verified surface opens a popup that
/// shows the article of the word itself. Deck states need the app stores;
/// the quick-add offer is pinned by the `token-popup-add` e2e scenario.
#[wasm_bindgen_test]
async fn verified_surface_opens_popup_with_own_gloss() {
    // Arrange
    let (wrapper, _mount) = mount_gate_text();

    // Act
    wait_for_selector(&wrapper, ".token-surface").await;
    let surface = wrapper
        .query_selector(".token-surface")
        .unwrap()
        .expect("verified surface rendered")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("surface is an HtmlElement")
        .clone();
    surface.click();
    tick().await;
    tick().await;

    // Assert
    let popup = wrapper
        .query_selector(".token-popup")
        .unwrap()
        .expect("verified surface opens its popup");
    assert!(
        popup
            .text_content()
            .as_deref()
            .is_some_and(|t| t.contains(GLOSS)),
        "popup carries the word's own gloss, got {:?}",
        popup.text_content()
    );
    assert!(
        !popup.text_content().unwrap_or_default().contains("Нагоя"),
        "the popup shows no neighbour's gloss"
    );

    surface.click();
    tick().await;
    tick().await;
    assert!(
        wrapper.query_selector(".token-popup").unwrap().is_none(),
        "second click closes the popup"
    );
}
