//! WASM render tests for content components: `MarkdownText`,
//! `AudioButtons`, the `derive_test_id` helper, and `hide_boot_splash`.

#![allow(clippy::unwrap_used, clippy::expect_used)] // WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
#![cfg(all(target_arch = "wasm32", test))]

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen_test::*;

use crate::test_support::{create_wrapper, mount_to_wrapper, mount_with_stores};
use crate::ui_components::{AudioButtons, MarkdownText, MarkdownVariant, derive_test_id};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// MarkdownText
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn markdown_text_renders_html_content() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <MarkdownText
                content=Signal::derive(|| "**bold** statement".to_string())
                known_kanji=HashSet::new()
                furigana=false
                test_id="mdx1"
            />
        }
        .into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"mdx1\"]")
        .unwrap()
        .unwrap();
    assert!(
        el.inner_html().contains("<strong>bold</strong>"),
        "bold markdown must render as <strong>; got: {}",
        el.inner_html()
    );
}

#[wasm_bindgen_test]
async fn markdown_text_default_variant_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <MarkdownText
                content=Signal::derive(|| "x".to_string())
                known_kanji=HashSet::new()
                furigana=false
                test_id="mdx2"
            />
        }
        .into_any()
    });
    tick().await;

    let class = wrapper
        .query_selector("[data-testid=\"mdx2\"]")
        .unwrap()
        .unwrap()
        .get_attribute("class")
        .unwrap_or_default();
    assert!(class.contains("markdown-text"), "got: {class}");
    assert!(class.contains("prose-sm"), "got: {class}");
}

#[wasm_bindgen_test]
async fn markdown_text_large_variant_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <MarkdownText
                content=Signal::derive(|| "x".to_string())
                known_kanji=HashSet::new()
                furigana=false
                variant=Signal::from(MarkdownVariant::Large)
                test_id="mdx3"
            />
        }
        .into_any()
    });
    tick().await;

    let class = wrapper
        .query_selector("[data-testid=\"mdx3\"]")
        .unwrap()
        .unwrap()
        .get_attribute("class")
        .unwrap_or_default();
    assert!(class.contains("prose-lg"), "got: {class}");
}

#[wasm_bindgen_test]
async fn markdown_text_reactive_content_change() {
    let wrapper = create_wrapper();
    let (set, get) = crate::test_support::shared_cell::<RwSignal<String>>();
    mount_to_wrapper(&wrapper, move || {
        let content = RwSignal::new("first".to_string());
        set.set(Some(content));
        view! {
            <MarkdownText content=content known_kanji=HashSet::new() furigana=false test_id="mdx4" />
        }
        .into_any()
    });
    let content = get.get().expect("captured");
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"mdx4\"]")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap()
            .contains("first")
    );

    content.set("**second**".to_string());
    tick().await;

    let html = wrapper
        .query_selector("[data-testid=\"mdx4\"]")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("<strong>second</strong>"),
        "content change must re-render; got: {html}"
    );
}

/// The precompute view entry for one exact JP string: `彼` reads `かれ`.
fn install_reading_precompute(text: &str) {
    use origa::domain::{
        PartOfSpeech, PrecomputedEntry, PrecomputedToken, install_precomputed_entry,
    };

    install_precomputed_entry(
        text,
        PrecomputedEntry {
            furigana_spans: vec![origa::domain::AnnotatedSpan {
                text: "彼".to_string(),
                reading: Some("かれ".to_string()),
                reading_spans: vec![origa::dictionary::furigana_dict::ReadingSpan {
                    start_index: 0,
                    end_index: 0,
                    text: "かれ".to_string(),
                }],
            }],
            tokens: vec![PrecomputedToken {
                surface: "彼".to_string(),
                base: "彼".to_string(),
                reading: "かれ".to_string(),
                pos: PartOfSpeech::Noun,
            }],
        },
    );
}

/// Mounts a `furigana = true` block with the tokenizer pinned not-ready and
/// no precompute view, and asserts the first render ships plain. Returns
/// the block's html reader and the two readiness signals of the store.
async fn mount_block_before_sources(
    test_id: &'static str,
) -> (impl Fn() -> String, RwSignal<bool>, RwSignal<bool>) {
    use crate::loaders::dictionary::{TOKENIZER_LOADING, force_tokenizer_state_for_test};

    const TEXT: &str = "彼は学生です。";
    let _state_guard = force_tokenizer_state_for_test(TOKENIZER_LOADING);
    origa::domain::reset_precomputed_store();

    let wrapper = create_wrapper();
    let (set_dict, get_dict) = crate::test_support::shared_cell::<RwSignal<bool>>();
    let (set_precompute, get_precompute) = crate::test_support::shared_cell::<RwSignal<bool>>();
    mount_with_stores(&wrapper, move |auth, _| {
        set_dict.set(Some(auth.is_dictionary_loaded));
        set_precompute.set(Some(auth.is_grammar_precompute_installed));
        view! {
            <MarkdownText
                content=Signal::derive(|| TEXT.to_string())
                known_kanji=HashSet::new()
                furigana=true
                test_id
            />
        }
        .into_any()
    });
    let tokenizer_ready = get_dict.get().expect("captured");
    let precompute_ready = get_precompute.get().expect("captured");
    tick().await;

    let html = move || {
        wrapper
            .query_selector(&format!("[data-testid=\"{test_id}\"]"))
            .unwrap()
            .unwrap()
            .inner_html()
    };
    assert!(
        !html().contains("furigana-ruby"),
        "no source is ready yet, the block must ship plain; got: {}",
        html()
    );
    install_reading_precompute(TEXT);
    (html, tokenizer_ready, precompute_ready)
}

/// A block rendered before any furigana source is ready ships plain
/// text; once a source readies, the same mount must re-render with ruby
/// (uwuwu#3016: `Memo` used to keep the first render until the page was
/// reopened). This test pins the `Memo` dependency on the tokenizer flag:
/// the readings themselves come from the installed precompute entry, the
/// live tokenizer stays out of the wasm test run.
#[wasm_bindgen_test]
async fn markdown_text_furigana_follows_tokenizer_flag() {
    let (html, tokenizer_ready, _precompute_ready) = mount_block_before_sources("mdx9").await;

    tokenizer_ready.set(true);
    tick().await;

    assert!(
        html().contains("furigana-ruby"),
        "a raised tokenizer flag must re-render the mounted block with ruby; got: {}",
        html()
    );
    origa::domain::reset_precomputed_store();
}

/// Same contract for the grammar precompute view: it installs after the
/// first render and the store announces it through its own signal.
#[wasm_bindgen_test]
async fn markdown_text_furigana_follows_precompute_install() {
    let (html, _tokenizer_ready, precompute_ready) = mount_block_before_sources("mdx10").await;

    precompute_ready.set(true);
    tick().await;

    assert!(
        html().contains("furigana-ruby"),
        "an installed precompute view must re-render the mounted block with ruby; got: {}",
        html()
    );
    origa::domain::reset_precomputed_store();
}

// ═══════════════════════════════════════════════════════════════════════
// AudioButtons
// ══════════════════════════════════════════════════════════════════════
// NOT TESTED HERE: rendering with Japanese text requires the lindera
// dictionary (`SEGMENTER` static) which is CDN-loaded at app startup and
// unavailable in component tests — `get_reading_from_text` panics with
// `RuntimeError: unreachable` without it. Covered by E2E instead.

#[wasm_bindgen_test]
async fn audio_buttons_empty_text_render_nothing() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <AudioButtons text="" audio_path=None test_id="ab3" /> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector(".audio-buttons");
    assert!(
        el.is_ok_and(|e| e.is_none()),
        "empty text and no audio path → nothing rendered"
    );
}

/// #528: an example button with a CDN audio_path must render enabled
/// regardless of speech-synthesis support (has_content = path.is_some());
/// Japanese text segmentation stays unavailable here (see the note above),
/// but the path alone must carry the button.
#[wasm_bindgen_test]
async fn audio_buttons_with_audio_path_renders_enabled() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <AudioButtons
                text=""
                audio_path=Some("examples/audio/012345.opus".to_string())
                test_id="ab-audio"
            />
        }
        .into_any()
    });
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"ab-audio\"]")
        .expect("button rendered")
        .expect("query_selector returned node");
    assert!(
        !btn.get_attribute("disabled").is_some(),
        "CDN-path button is enabled without speech synthesis"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// derive_test_id helper
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn derive_test_id_combines_base_and_suffix() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let derived = derive_test_id(Signal::derive(|| "base".to_string()), "action");
        view! { <span data-testid=move || derived.get()>"x"</span> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("[data-testid=\"base-action\"]");
    assert!(
        el.is_ok_and(|e| e.is_some()),
        "base + suffix must combine into base-action"
    );
}

#[wasm_bindgen_test]
async fn derive_test_id_empty_base_uses_suffix_alone() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        let derived = derive_test_id(Signal::from(String::new()), "action");
        view! { <span data-testid=move || derived.get()>"x"</span> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("[data-testid=\"action\"]");
    assert!(
        el.is_ok_and(|e| e.is_some()),
        "empty base must fall back to the bare suffix"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// boot_splash
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn hide_boot_splash_fades_then_removes_splash_node() {
    // Arrange: a static splash node as in index.html
    let document = web_sys::window().unwrap().document().unwrap();
    let splash = document.create_element("div").unwrap();
    splash.set_id("origa-boot-splash");
    let _ = document.body().unwrap().append_child(&splash);

    // Act
    crate::ui_components::hide_boot_splash();
    // Poll: SETTLE_MS (60) applies the hidden class, FADE_OUT_MS (300)
    // removes the node.
    let hidden = crate::test_support::wait_until(
        || {
            splash
                .get_attribute("class")
                .is_some_and(|c| c.contains("origa-boot-splash--hidden"))
        },
        20,
        25,
    )
    .await;
    let removed = crate::test_support::wait_until(
        || document.get_element_by_id("origa-boot-splash").is_none(),
        20,
        25,
    )
    .await;

    // Assert
    assert!(hidden, "splash must get the hidden class during fade");
    assert!(removed, "splash node must be removed after the fade window");
}
