//! WASM render pins for the kanji detail overview (uwuwu#2648, audit
//! #2564 phase 3, slice S3).
//!
//! The mobile overview used to render the answer description as its
//! first block under the tabs (a duplicate of the hero meaning) and
//! each example word with a first-character box. Both removals are
//! pinned here so they cannot silently return. The desktop detail
//! list is inline markup in `kanji_detail.rs` (mounting the whole
//! detail needs repository/CDN contexts); its frame is part of the
//! #2649 baseline recapture.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use std::collections::HashSet;
use wasm_bindgen_test::*;

use super::kanji_detail_parts::MobileOverview;
use crate::test_support::{create_wrapper, mount_with_i18n};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn mobile_overview_has_no_first_char_box_or_description_block() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <MobileOverview
                has_components=false
                components_stored=StoredValue::new(String::new())
                components_title=Signal::derive(|| "Радикалы".to_string())
                has_examples=Memo::new(|_| true)
                vocabulary_title=Signal::derive(|| "Примеры".to_string())
                example_words=Memo::new(|_| {
                    vec![("食べる".to_string(), "есть".to_string())]
                })
                known_kanji=HashSet::new()
            />
        }
        .into_any()
    });
    tick().await;

    let items = wrapper.query_selector_all(".kanji-vocab-item").unwrap();
    assert_eq!(
        items.length(),
        1,
        "the example word must render as a vocab item; DOM: {}",
        wrapper.inner_html()
    );
    assert!(
        wrapper
            .query_selector(".kanji-vocab-item-kanji")
            .unwrap()
            .is_none(),
        "first-character box must not render (uwuwu#2648); DOM: {}",
        wrapper.inner_html()
    );
    // The removed description block was the first section under the
    // tabs and carried no section title; the first section now must
    // be the titled examples section.
    let first_section = wrapper
        .query_selector(".kanji-detail-section")
        .unwrap()
        .expect("examples section must render");
    assert!(
        first_section
            .query_selector(".kanji-detail-section-title")
            .unwrap()
            .is_some(),
        "first section must be the titled examples section, not a returned description block"
    );
}
