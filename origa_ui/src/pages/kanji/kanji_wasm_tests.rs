//! WASM render test for `pages/kanji`: the `KanjiDetail` writing tab.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::pages::kanji::KanjiDetail;
use crate::repository::HybridUserRepository;
use crate::test_support::{
    create_wrapper, install_session_for_user, mount_with_router_and_stores, require_dead_trailbase,
    restore_pathname, test_user, vocabulary_study_card, wait_until,
};
use origa::traits::UserRepository;

wasm_bindgen_test_configure!(run_in_browser);

/// Router host carrying the real `/kanji/:id` route: `TestRouterHost`
/// mounts a bare `<Router>` without `<Routes>`, so `use_params_map`
/// inside `KanjiDetail` would never see the card id.
#[component]
fn KanjiDetailRouteHost() -> impl IntoView {
    use leptos_router::components::{Route, Routes};
    use leptos_router::path;

    view! {
        <Routes fallback=|| view! { <div></div> }>
            <Route path=path!("kanji/:id") view=KanjiDetail />
        </Routes>
    }
}

/// The mobile writing tab wrapper carries no `kanji-detail-section`
/// class (uwuwu#2564 phase 1, pinned by uwuwu#2715): re-adding it would
/// stack the section divider (`padding`/`margin`/`border-top` from
/// `.kanji-detail-section`) above the stroke grid. The sibling
/// drawing-practice wrapper keeps the class — that in-page control
/// proves the selector and the class are live in the same tab block.
#[wasm_bindgen_test]
async fn kanji_detail_writing_tab_wrapper_has_no_detail_section_class() {
    // Arrange
    require_dead_trailbase().await;
    // No kanji fixture exists in component tests (`KanjiCard::new` needs
    // the CDN dictionary; see `test_support`); the page consumes the
    // card id and renders the writing tab for any card kind, so the
    // layout pin seeds the prescribed vocabulary fixture.
    let mut user = test_user("kanji-detail-writing");
    let seeded = vocabulary_study_card("日");
    user.create_card(seeded.card().clone()).expect("seed card");
    let card_id = *user
        .knowledge_set()
        .study_cards()
        .keys()
        .next()
        .expect("seeded card id");
    let repo = HybridUserRepository::new();
    repo.save(&user).await.expect("seed user");
    let _session = install_session_for_user(&user);

    let window = web_sys::window().expect("window");
    let original_path = window.location().pathname().unwrap_or_default();
    window
        .history()
        .expect("history")
        .push_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("/kanji/{card_id}")),
        )
        .expect("push /kanji/<id>");

    let wrapper = create_wrapper();
    let _mount = mount_with_router_and_stores(&wrapper, Some(user.clone()), || {
        view! { <KanjiDetailRouteHost /> }.into_any()
    });

    // Act: wait for the seeded card to load, then open the writing tab.
    let tab_ready = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"kanji-detail-tabs-writing\"]")
                .ok()
                .flatten()
                .is_some()
        },
        50,
        100,
    )
    .await;
    assert!(
        tab_ready,
        "kanji detail must render the writing tab once the seeded card loads"
    );
    let tab = wrapper
        .query_selector("[data-testid=\"kanji-detail-tabs-writing\"]")
        .expect("writing tab query")
        .expect("writing tab rendered");
    tab.dyn_ref::<web_sys::HtmlElement>()
        .expect("tab is an element")
        .click();
    tick().await;

    // Assert
    let section = wait_until(
        || {
            wrapper
                .query_selector(".kanji-detail-mobile .kanji-writing-section")
                .ok()
                .flatten()
                .is_some()
        },
        50,
        100,
    )
    .await;
    assert!(section, "the writing tab must render its stroke section");
    let section = wrapper
        .query_selector(".kanji-detail-mobile .kanji-writing-section")
        .expect("writing section query")
        .expect("writing section rendered");
    let writing_wrapper = section
        .parent_element()
        .expect("writing section has a wrapper element");

    // Control: the sibling practice wrapper in the same tab keeps the
    // class, so its absence above is a real signal, not a dead selector.
    let practice = wrapper
        .query_selector("[data-testid=\"kanji-detail-writing-mobile\"]")
        .expect("practice query")
        .expect("drawing practice rendered in the writing tab");
    let practice_wrapper = practice
        .parent_element()
        .expect("drawing practice has a wrapper element");
    assert!(
        practice_wrapper
            .class_list()
            .contains("kanji-detail-section"),
        "control: the practice wrapper must keep kanji-detail-section; got class={:?}",
        practice_wrapper.get_attribute("class")
    );
    assert!(
        !writing_wrapper
            .class_list()
            .contains("kanji-detail-section"),
        "the writing tab wrapper must not carry kanji-detail-section (stacked divider, uwuwu#2564); got class={:?}",
        writing_wrapper.get_attribute("class")
    );

    // Cleanup: the suite shares one page, one IDB and one session cache.
    drop(_mount);
    restore_pathname(&original_path);
    repo.delete(user.id()).await.expect("seeded user removed");
    drop(_session);
}
