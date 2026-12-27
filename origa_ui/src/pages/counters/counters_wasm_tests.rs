//! WASM render tests for `pages/counters`: the list item shows the
//! progress of the counter by its bindings (`CounterCard::binding_progress`,
//! uwuwu#3102).

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use origa::domain::{Card, CounterCard, KnowledgeSet, NativeLanguage, StudyCard};
use wasm_bindgen_test::*;

use crate::pages::counters::counter_card_item::CounterCardItem;
use crate::test_support::{create_wrapper, mount_with_router};

wasm_bindgen_test_configure!(run_in_browser);

/// Renders one counter card and returns the «known/total» part of its
/// bindings label.
async fn rendered_binding_progress(study_card: StudyCard) -> String {
    let wrapper = create_wrapper();
    let mounted_card = StoredValue::new(study_card);
    let _mount = mount_with_router(&wrapper, move || {
        view! {
            <CounterCardItem
                study_card=mounted_card.with_value(|card| card.clone())
                native_language=Signal::derive(|| NativeLanguage::English)
                on_toggle_favorite=Callback::new(|_| {})
                on_mark_as_known=Callback::new(|_| {})
                on_delete=Callback::new(|_| {})
                is_deleting=Signal::derive(|| false)
            />
        }
        .into_any()
    });
    tick().await;

    wrapper
        .query_selector("[data-testid=\"counter-card-bindings\"]")
        .expect("query works")
        .expect("the bindings label renders for a counter")
        .text_content()
        .expect("label text")
        .split_whitespace()
        .next_back()
        .expect("known/total")
        .to_string()
}

#[wasm_bindgen_test]
async fn counter_card_item_renders_binding_progress() {
    origa::dictionary::counters::init_minimal_counters();
    let mut counter = CounterCard::new("本");
    counter.ensure_registry_bindings();
    let total = counter.bindings().len();
    let mut set = KnowledgeSet::new();
    let card_id = *set
        .create_card(Card::Counter(counter))
        .expect("counter card")
        .card_id();
    let fresh = set.study_cards()[&card_id].clone();
    assert_eq!(fresh.status(), origa::domain::CardStatus::New);
    assert_eq!(
        rendered_binding_progress(fresh).await,
        format!("0/{total}"),
        "a fresh counter shows 0 known bindings"
    );

    // The same card with every binding marked known by the domain.
    let mut counter = CounterCard::new("本");
    counter.ensure_registry_bindings();
    counter.mark_all_bindings_known();
    let mut known_set = KnowledgeSet::new();
    let known_id = *known_set
        .create_card(Card::Counter(counter))
        .expect("counter card")
        .card_id();
    let rated = known_set.study_cards()[&known_id].clone();
    let (known, rated_total) = match rated.card() {
        Card::Counter(c) => c.binding_progress(),
        other => panic!("expected counter, got {other:?}"),
    };
    assert_eq!((known, rated_total), (total, total), "fixture: all known");
    assert_eq!(
        rendered_binding_progress(rated).await,
        format!("{known}/{total}"),
        "the list item shows the domain progress"
    );
}
