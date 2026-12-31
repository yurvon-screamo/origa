//! WASM render test for `pages/kanji`: the `KanjiDetail` stroke reference.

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

/// uwuwu #3447: sensor writing practice is gone from the kanji detail —
/// no writing tab, no drawing practice; the stroke-order reference
/// stays in the mobile overview.
#[wasm_bindgen_test]
async fn kanji_detail_mobile_shows_stroke_order_without_writing_practice() {
    // Arrange
    require_dead_trailbase().await;
    // No kanji fixture exists in component tests (`KanjiCard::new` needs
    // the CDN dictionary; see `test_support`); the page consumes the
    // card id and renders the detail page for any card kind, so the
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

    // Act + Assert: the stroke reference renders in the overview…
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
    assert!(
        section,
        "the mobile overview must render the stroke section"
    );
    // …and neither the writing tab nor the drawing practice exists.
    assert!(
        wrapper
            .query_selector("[data-testid=\"kanji-detail-tabs-writing\"]")
            .unwrap()
            .is_none(),
        "the writing tab is removed"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"kanji-detail-writing-mobile\"]")
            .unwrap()
            .is_none(),
        "the drawing practice is removed"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"kanji-detail-writing\"]")
            .unwrap()
            .is_none(),
        "the desktop drawing practice is removed"
    );

    // Cleanup: the suite shares one page, one IDB and one session cache.
    drop(_mount);
    restore_pathname(&original_path);
    repo.delete(user.id()).await.expect("seeded user removed");
    drop(_session);
}
