//! Probes for the Sentry family RUST-5/RUST-9 (`reactive_graph` `traits.rs:732`,
//! `WithValue::with_value`): a `/words` click followed by a read of a reactive
//! value whose owner is already disposed (uwuwu#3273).
//!
//! Every probe drives the real `Words` page through the DOM, disposes the page
//! at the point the breadcrumb timeline makes plausible, and fails on any panic
//! that escapes into a detached task.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

use crate::pages::words::Words;
use crate::test_support::{
    arm_task_panic_detector, assert_no_task_panic, create_wrapper, install_session_for_user,
    mount_with_router_and_stores, require_tokenizer_or_skip, test_user, wait_until,
};
use origa::traits::UserRepository;

wasm_bindgen_test_configure!(run_in_browser);

/// The gap between the click and the panic in the four Sentry events.
const SETTLE_MS: u32 = 400;

struct Page {
    wrapper: web_sys::Element,
    _mount: leptos::mount::UnmountHandle<leptos::tachys::view::any_view::AnyViewState>,
    _session: crate::test_support::SessionGuard,
}

/// Seeds a user with two vocabulary cards, so the list renders a non-empty
/// grid and the creation refresh rebuilds it. With `seam` the e2e inbox
/// seam flag is set before the mount, so the transcript screen is reachable.
async fn mount_words(seam: bool) -> Page {
    set_seam_flag(seam);
    crate::test_support::require_dead_trailbase().await;
    let mut user = test_user("disposed-probe");
    for word in ["日", "猫"] {
        user.create_card(
            crate::test_support::vocabulary_study_card(word)
                .card()
                .clone(),
        )
        .expect("seed card");
    }
    crate::repository::HybridUserRepository::new()
        .save(&user)
        .await
        .expect("seed user");
    let session = install_session_for_user(&user);
    let wrapper = create_wrapper();
    let mount = mount_with_router_and_stores(&wrapper, Some(user.clone()), || {
        provide_context(crate::pages::shared::ListUiStore::new());
        view! { <Words /> }.into_any()
    });
    let page = Page {
        wrapper,
        _mount: mount,
        _session: session,
    };
    let listed = wait_until(
        || find(&page.wrapper, "words-card-item").is_some(),
        100,
        100,
    )
    .await;
    assert!(listed, "the seeded cards render");
    page
}

fn set_seam_flag(on: bool) {
    let storage = web_sys::window()
        .expect("window")
        .local_storage()
        .ok()
        .flatten();
    storage
        .as_ref()
        .expect("local storage")
        .set_item("__origa_e2e_seam", if on { "1" } else { "0" })
        .expect("seam flag");
}

/// Delivers three sentences through the inbox seam: the drawer opens on
/// the transcript screen.
async fn deliver_transcript() {
    let registered = wait_until(
        || {
            !js_sys::Reflect::get(
                &js_sys::global()
                    .dyn_into::<js_sys::Object>()
                    .expect("global"),
                &JsValue::from_str("__ORIGA_TEST_INBOX__"),
            )
            .unwrap()
            .is_undefined()
        },
        100,
        100,
    )
    .await;
    assert!(registered, "the inbox seam registers on the window");
    let sentences = js_sys::Array::new();
    for sentence in ["猫は魚を食べる。", "犬は走る。", "鳥は飛ぶ。"] {
        sentences.push(&JsValue::from_str(sentence));
    }
    let payload = js_sys::Object::new();
    js_sys::Reflect::set(
        &payload,
        &JsValue::from_str("kind"),
        &JsValue::from_str("transcript"),
    )
    .expect("kind");
    js_sys::Reflect::set(&payload, &JsValue::from_str("sentences"), &sentences).expect("sentences");
    js_sys::Reflect::get(
        &js_sys::global()
            .dyn_into::<js_sys::Object>()
            .expect("global"),
        &JsValue::from_str("__ORIGA_TEST_INBOX__"),
    )
    .expect("seam")
    .dyn_into::<js_sys::Function>()
    .expect("seam function")
    .call1(&JsValue::NULL, &payload)
    .expect("deliver");
}

fn find(wrapper: &web_sys::Element, test_id: &str) -> Option<web_sys::HtmlElement> {
    wrapper
        .query_selector(&format!("[data-testid=\"{test_id}\"]"))
        .unwrap()
        .map(|node| node.unchecked_into())
}

fn click(wrapper: &web_sys::Element, test_id: &str) {
    find(wrapper, test_id)
        .unwrap_or_else(|| panic!("{test_id} must be on screen"))
        .click();
}

fn type_text(wrapper: &web_sys::Element, text: &str) {
    let input = find(wrapper, "words-drawer-textarea").expect("textarea");
    input
        .dyn_ref::<web_sys::HtmlTextAreaElement>()
        .unwrap_or_else(|| panic!("textarea element"))
        .set_value(text);
    input
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .expect("input event");
}

async fn settle() {
    tick().await;
    gloo_timers::future::TimeoutFuture::new(SETTLE_MS).await;
    tick().await;
}

async fn open_drawer(page: &Page) {
    tick().await;
    click(&page.wrapper, "words-add-btn");
    tick().await;
    assert!(
        find(&page.wrapper, "words-drawer-textarea").is_some(),
        "the add drawer opens"
    );
}

async fn analyze_to_preview(page: &Page) {
    type_text(&page.wrapper, "猫は魚を食べる");
    tick().await;
    click(&page.wrapper, "words-drawer-analyze-btn");
    let preview = wait_until(
        || find(&page.wrapper, "words-drawer-preview").is_some(),
        100,
        100,
    )
    .await;
    assert!(
        preview,
        "analysis reaches the preview stage; drawer: {}",
        page.wrapper.text_content().unwrap_or_default()
    );
}

/// Replaces `navigator.mediaDevices.getUserMedia` with a function built
/// from `body` for the rest of the page: a pending request keeps the record
/// panel in «Starting», a rejection ends it.
fn stub_microphone(body: &str) -> js_sys::Function {
    let function = js_sys::Function::new_no_args(body);
    let devices = web_sys::window()
        .expect("window")
        .navigator()
        .media_devices()
        .expect("devices");
    js_sys::Reflect::set(
        devices.as_ref(),
        &JsValue::from_str("getUserMedia"),
        &function,
    )
    .expect("override getUserMedia");
    function
}

/// Builds a `drop` event carrying `deck.apkg` with the given bytes and
/// fires it on the Anki zone of the drawer.
fn drop_file(wrapper: &web_sys::Element, bytes: &[u8]) {
    let file = web_sys::File::new_with_u8_slice_sequence(
        &js_sys::Uint8Array::from(bytes).into(),
        "deck.apkg",
    )
    .expect("file");
    let fire = js_sys::Function::new_with_args("zone, file", DROP_SCRIPT);
    let args = js_sys::Array::new();
    args.push(&find(wrapper, "anki-import-drop-zone").expect("anki drop zone"));
    args.push(&file);
    js_sys::Reflect::apply(&fire, &JsValue::NULL, &args).expect("drop dispatch");
}

const DROP_SCRIPT: &str = r#"
    const transfer = new DataTransfer();
    transfer.items.add(file);
    zone.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer }));
"#;

// ═══════════════════════════════════════════════════════════════════════
// P1: the add-words drawer
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn p1_dispose_right_after_opening_the_drawer() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let page = mount_words(false).await;
    open_drawer(&page).await;
    settle().await;
    drop(page);
    settle().await;
    assert_no_task_panic("P1: dispose with the drawer open");
}

#[wasm_bindgen_test]
async fn p1_dispose_while_the_text_is_analyzed() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    if !require_tokenizer_or_skip("P1 analysis").await {
        return;
    }
    let page = mount_words(false).await;
    open_drawer(&page).await;
    type_text(&page.wrapper, "猫は魚を食べる");
    tick().await;
    click(&page.wrapper, "words-drawer-analyze-btn");
    tick().await;
    drop(page);
    settle().await;
    assert_no_task_panic("P1: dispose during analysis");
}

#[wasm_bindgen_test]
async fn p1_dispose_while_the_selected_words_are_created() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    if !require_tokenizer_or_skip("P1 creation").await {
        return;
    }
    let page = mount_words(false).await;
    open_drawer(&page).await;
    analyze_to_preview(&page).await;
    click(&page.wrapper, "words-drawer-add-btn");
    tick().await;
    drop(page);
    settle().await;
    assert_no_task_panic("P1: dispose during creation");
}

#[wasm_bindgen_test]
async fn p1_dispose_right_after_the_creation_closes_the_drawer() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    if !require_tokenizer_or_skip("P1 creation end").await {
        return;
    }
    let page = mount_words(false).await;
    open_drawer(&page).await;
    analyze_to_preview(&page).await;
    click(&page.wrapper, "words-drawer-add-btn");
    let closed = wait_until(
        || find(&page.wrapper, "words-drawer-textarea").is_none(),
        100,
        100,
    )
    .await;
    assert!(closed, "creation closes the drawer");
    drop(page);
    settle().await;
    assert_no_task_panic("P1: dispose after the list refresh");
}

// ═══════════════════════════════════════════════════════════════════════
// P3, P5: tabs and the Anki import stage
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn p3_dispose_after_switching_tabs() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let page = mount_words(false).await;
    open_drawer(&page).await;
    for tab in ["anki", "audio", "image", "text"] {
        click(&page.wrapper, &format!("words-add-tabs-{tab}"));
        tick().await;
    }
    drop(page);
    settle().await;
    assert_no_task_panic("P3: dispose after tab switches");
}

#[wasm_bindgen_test]
async fn p5_dispose_while_the_anki_deck_is_parsed() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let page = mount_words(false).await;
    open_drawer(&page).await;
    click(&page.wrapper, "words-add-tabs-anki");
    tick().await;
    drop_file(&page.wrapper, b"not an apkg");
    tick().await;
    drop(page);
    settle().await;
    assert_no_task_panic("P5: dispose during the Anki parse");
}

#[wasm_bindgen_test]
async fn p5_dispose_after_the_anki_stage_settles() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let page = mount_words(false).await;
    open_drawer(&page).await;
    click(&page.wrapper, "words-add-tabs-anki");
    tick().await;
    drop_file(&page.wrapper, b"not an apkg");
    let settled = wait_until(
        || find(&page.wrapper, "anki-import-retry-btn").is_some(),
        100,
        100,
    )
    .await;
    assert!(settled, "an invalid deck reaches the error stage");
    drop(page);
    settle().await;
    assert_no_task_panic("P5: dispose after the Anki error stage");
}

// ═══════════════════════════════════════════════════════════════════════
// P2: the record button of the audio tab
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn p2_dispose_while_the_recording_starts() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _mic = stub_microphone("return new Promise(function () {});");
    let page = mount_words(false).await;
    open_drawer(&page).await;
    click(&page.wrapper, "words-add-tabs-audio");
    tick().await;
    click(&page.wrapper, "words-record-btn");
    tick().await;
    drop(page);
    settle().await;
    assert_no_task_panic("P2: dispose during the record start");
}

#[wasm_bindgen_test]
async fn p2_dispose_after_the_microphone_is_refused() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _refused =
        stub_microphone("return Promise.reject(new DOMException('no', 'NotAllowedError'));");
    let page = mount_words(false).await;
    open_drawer(&page).await;
    click(&page.wrapper, "words-add-tabs-audio");
    tick().await;
    click(&page.wrapper, "words-record-btn");
    let alert = wait_until(
        || {
            find(&page.wrapper, "words-record-btn")
                .is_some_and(|b| !b.unchecked_into::<web_sys::HtmlButtonElement>().disabled())
        },
        100,
        100,
    )
    .await;
    assert!(alert, "the refused microphone returns to idle");
    drop(page);
    settle().await;
    assert_no_task_panic("P2: dispose after the refused microphone");
}

// ═══════════════════════════════════════════════════════════════════════
// P6: the transcript screen of the audio tab
// ═══════════════════════════════════════════════════════════════════════

/// `None` when the tokenizer dictionary is unavailable: the analysis the
/// transcript buttons start cannot run there, so the probes skip.
async fn open_transcript(seam: bool) -> Option<Page> {
    if !require_tokenizer_or_skip("P6 transcript").await {
        set_seam_flag(false);
        return None;
    }
    let page = mount_words(seam).await;
    deliver_transcript().await;
    let shown = wait_until(
        || find(&page.wrapper, "words-transcript-analyze-btn").is_some(),
        100,
        100,
    )
    .await;
    assert!(
        shown,
        "the transcript screen opens; flag={:?}; drawer: {}",
        web_sys::window()
            .expect("window")
            .local_storage()
            .ok()
            .flatten()
            .and_then(|st| st.get_item("__origa_e2e_seam").ok().flatten()),
        page.wrapper.text_content().unwrap_or_default()
    );
    Some(page)
}

async fn finish_probe(page: Page, context: &str) {
    drop(page);
    settle().await;
    set_seam_flag(false);
    assert_no_task_panic(context);
}

#[wasm_bindgen_test]
async fn p6_dispose_right_after_the_transcript_screen_opens() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let Some(page) = open_transcript(true).await else {
        return;
    };
    finish_probe(page, "P6: dispose on the transcript screen").await;
}

#[wasm_bindgen_test]
async fn p6_dispose_while_the_selected_sentences_are_analyzed() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let Some(page) = open_transcript(true).await else {
        return;
    };
    click(&page.wrapper, "words-transcript-analyze-btn");
    tick().await;
    finish_probe(page, "P6: dispose during the transcript analysis").await;
}

#[wasm_bindgen_test]
async fn p6_dispose_while_all_transcript_text_is_analyzed() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let Some(page) = open_transcript(true).await else {
        return;
    };
    click(&page.wrapper, "words-transcript-use-all-btn");
    tick().await;
    finish_probe(page, "P6: dispose during the use-all analysis").await;
}

#[wasm_bindgen_test]
async fn p6_dispose_after_leaving_the_transcript_screen() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let Some(page) = open_transcript(true).await else {
        return;
    };
    click(&page.wrapper, "words-transcript-back-btn");
    tick().await;
    finish_probe(page, "P6: dispose after the transcript back button").await;
}

// ═══════════════════════════════════════════════════════════════════════
// The delete confirmation modal of a word card
// ═══════════════════════════════════════════════════════════════════════

fn first_card(wrapper: &web_sys::Element, suffix: &str) -> Option<web_sys::HtmlElement> {
    wrapper
        .query_selector(&format!("[data-testid=\"words-card-item-{suffix}\"]"))
        .unwrap()
        .map(|node| node.unchecked_into())
}

#[wasm_bindgen_test]
async fn delete_dispose_while_the_card_is_deleted() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let page = mount_words(false).await;
    first_card(&page.wrapper, "delete-btn")
        .expect("delete button")
        .click();
    tick().await;
    click(&page.wrapper, "words-delete-modal-confirm");
    tick().await;
    finish_probe(page, "delete: dispose during the deletion").await;
}

#[wasm_bindgen_test]
async fn delete_dispose_during_the_modal_close_animation() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let page = mount_words(false).await;
    first_card(&page.wrapper, "delete-btn")
        .expect("delete button")
        .click();
    tick().await;
    click(&page.wrapper, "words-delete-modal-cancel");
    tick().await;
    finish_probe(page, "delete: dispose during the modal close").await;
}

#[wasm_bindgen_test]
async fn card_actions_dispose_right_after_the_click() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let page = mount_words(false).await;
    first_card(&page.wrapper, "favorite-btn")
        .expect("favorite button")
        .click();
    tick().await;
    first_card(&page.wrapper, "mark-known-btn")
        .expect("mark-as-known button")
        .click();
    tick().await;
    finish_probe(
        page,
        "card actions: dispose after favorite and mark as known",
    )
    .await;
}
