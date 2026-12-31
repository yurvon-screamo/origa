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
