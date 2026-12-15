//! WASM render tests for `pages/grammar` presentational components.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen_test::*;

use super::grammar_detail_hero_card::GrammarDetailHeroCard;
use crate::test_support::{create_wrapper, mount_with_i18n};
use crate::ui_components::TagVariant;

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// GrammarDetailHeroCard hero order (uwuwu#2564 phase 1)
// ═══════════════════════════════════════════════════════════════════════

/// The desktop hero card shows the pattern form first and the short
/// description below it (the sanctioned mobile order, pinned here on
/// GrammarDetailHeroCard only — the mobile hero is separate inline
/// markup in grammar_detail.rs and is covered by frames, not this
/// test); the description must not precede the form again.
#[wasm_bindgen_test]
async fn grammar_hero_form_precedes_meaning() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let short_description = Memo::new(|_| "Вежливая форма".to_string());
        view! {
            <GrammarDetailHeroCard
                title_stored=StoredValue::new("〜ます".to_string())
                short_description=short_description
                tag_variant=Signal::derive(|| TagVariant::Default)
                tag_label=Signal::derive(|| "НОВОЕ".to_string())
                known_kanji=std::collections::HashSet::new()
            />
        }
        .into_any()
    });
    tick().await;

    let header = wrapper
        .query_selector(".grammar-detail-hero-header")
        .unwrap()
        .expect("hero header must render");
    let children = header.children();
    assert_eq!(
        children.length(),
        2,
        "hero header must hold form + meaning; got {} children",
        children.length()
    );
    let first_class = children
        .item(0)
        .and_then(|el| el.get_attribute("class"))
        .unwrap_or_default();
    let second_class = children
        .item(1)
        .and_then(|el| el.get_attribute("class"))
        .unwrap_or_default();
    assert!(
        first_class.contains("grammar-detail-hero-form"),
        "the pattern form must be the first hero block; got class: {first_class}"
    );
    assert!(
        second_class.contains("grammar-detail-hero-meaning"),
        "the short description must follow the form; got class: {second_class}"
    );
}
