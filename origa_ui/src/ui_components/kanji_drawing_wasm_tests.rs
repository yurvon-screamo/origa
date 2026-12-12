#![cfg(all(target_arch = "wasm32", test))]

//! Browser test for the `KanjiDrawingPractice` drawing block: the
//! stroke-progress label is GONE (removed at the owner's request,
//! 11.11 — on wide viewports the canvas box is invisible against the
//! card, so the corner chip read as a floating label in empty space).
//! The contract pins the removal plus the controls contract
//! (uwuwu#2253): with the art resolved, the block renders the canvas,
//! an instruction line and the Clear/Hint controls — no progress
//! label, no stage wrapper, and no Skip without an `on_skip` prop.
//!
//! The label used to render only in the non-error branch, which needs
//! the kanji art to resolve. Deterministic offline setup (the
//! `kanji_art_heal_wasm_tests` recipe): a plausible SVG is seeded into
//! the CDN Cache Storage (same realm, string-backed 200) and the CDN is
//! marked unreachable — cache-first hits the seed, every network leg
//! refuses instantly, the manifest gate degrades to unfiltered.

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;

use crate::loaders::kanji_art_manifest::reset_kanji_art_state;
use crate::repository::cdn_provider::{
    CDN_CACHE_NAME, cdn_cache_url, clear_cdn_unreachable, mark_cdn_unreachable,
};
use crate::ui_components::KanjiDrawingPractice;

wasm_bindgen_test_configure!(run_in_browser);

/// 漢 — unused by the other kanji-art tests, so parallel cache access in
/// the same browser document cannot race on this entry.
const KANJI: &str = "漢";
const SVG: &str =
    "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M 20 20 L 80 80\" fill=\"none\"/></svg>";

struct UnreachableGuard;
impl Drop for UnreachableGuard {
    fn drop(&mut self) {
        clear_cdn_unreachable();
    }
}

async fn open_cache() -> web_sys::Cache {
    let window = web_sys::window().expect("no window");
    let caches = window.caches().expect("no CacheStorage");
    let cache = JsFuture::from(caches.open(CDN_CACHE_NAME))
        .await
        .expect("caches.open resolved");
    cache.dyn_into().expect("Cache")
}

async fn seed_kanji_art(cache: &web_sys::Cache, path: &str) {
    let response = web_sys::Response::new_with_opt_str(Some(SVG)).expect("Response");
    JsFuture::from(cache.put_with_str(&cdn_cache_url(path), &response))
        .await
        .expect("cache.put resolved");
}

async fn purge_kanji_art(cache: &web_sys::Cache, path: &str) {
    JsFuture::from(cache.delete_with_str(&cdn_cache_url(path)))
        .await
        .expect("cache.delete resolved");
}

/// Polls until the predicate holds, bounded: the LocalResource and the
/// effects settle within a few browser yields; the bound only guards
/// against a hung fetch (which the unreachable verdict prevents).
async fn wait_for(predicate: impl Fn() -> bool) -> bool {
    for _ in 0..50 {
        if predicate() {
            return true;
        }
        crate::utils::yield_to_browser().await;
        tick().await;
    }
    predicate()
}

/// The drawing area must have a visible functional boundary: the card
/// frame alone is too far away to show where to draw (uwuwu#1939).
/// The wasm runner has no dist CSS, so inject the real stylesheet.
#[wasm_bindgen_test]
async fn drawing_canvas_has_a_visible_boundary() {
    crate::test_support::inject_app_stylesheet();
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        view! { <KanjiDrawingPractice kanji={KANJI.to_string()} test_id="drawing" /> }.into_any()
    });
    let mounted = wait_for(|| {
        wrapper
            .query_selector("canvas.kanji-drawing-canvas")
            .is_ok_and(|el| el.is_some())
    })
    .await;
    assert!(mounted, "the drawing canvas must mount");

    let canvas = wrapper
        .query_selector("canvas.kanji-drawing-canvas")
        .unwrap()
        .expect("canvas");
    let style = web_sys::window()
        .expect("window")
        .get_computed_style(&canvas)
        .expect("computed style")
        .expect("style present");
    let border = style
        .get_property_value("border-top-width")
        .expect("border width");
    assert!(
        border.trim_end_matches("px").parse::<f64>().unwrap_or(0.0) > 0.0,
        "the canvas must show a functional boundary; border-top-width: {border}"
    );

    let root = web_sys::window()
        .expect("window")
        .document()
        .expect("document")
        .document_element()
        .expect("html element");
    let root_style = web_sys::window()
        .expect("window")
        .get_computed_style(&root)
        .expect("root style")
        .expect("style present");
    let token = root_style
        .get_property_value("--accent-terracotta")
        .unwrap_or_default();
    let hex = token.trim().trim_start_matches('#');
    assert!(hex.len() >= 6, "token --accent-terracotta: {token:?}");
    let channels = [0, 2, 4].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex channel"));
    let expected = format!("rgb({}, {}, {})", channels[0], channels[1], channels[2]);
    let actual = style
        .get_property_value("border-top-color")
        .unwrap_or_default();
    assert_eq!(
        actual.trim(),
        expected,
        "the boundary must use the drawing-guide token"
    );

    let canvas = canvas
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .expect("canvas");
    let rect = canvas.get_bounding_client_rect();
    let drift = (rect.width() - canvas.client_width() as f64) / 2.0;
    assert!(
        drift.abs() <= 1.0,
        "border-box may shift the drawing buffer by at most 1px; got {drift}"
    );
}

#[wasm_bindgen_test]
async fn drawing_block_renders_controls_without_progress_label() {
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let cache = open_cache().await;
    let art_path = format!("kanji_animations/{}.svg", urlencoding::encode(KANJI));
    seed_kanji_art(&cache, &art_path).await;

    // `fetch_kanji_art_svg` reaches `spawn_local` (the detached manifest
    // loader), which needs the Leptos executor — initialized by a mount
    // (the kanji_art_heal_wasm_tests recipe). This probe mount stays up
    // for the whole test.
    let executor_wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_to_wrapper(&executor_wrapper, move || {
        view! { <div data-testid="kanji-drawing-test-executor"></div> }.into_any()
    });

    // Isolation first: the seeded entry must resolve through the same
    // shared fetch the component uses — a failure here is a test-setup
    // problem, not a component problem.
    let direct = crate::loaders::kanji_art_manifest::fetch_kanji_art_svg(
        crate::loaders::kanji_bundle_store::KanjiBundleType::Animations,
        KANJI,
        &art_path,
    )
    .await;
    assert!(
        direct.is_some(),
        "the seeded art must resolve through fetch_kanji_art_svg in offline mode"
    );

    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        view! {
            <KanjiDrawingPractice kanji={KANJI.to_string()} test_id="drawing" />
        }
        .into_any()
    });

    // Act + Assert: once the art resolves, the block settles to
    // canvas-only — the stroke-progress chip (`.kanji-drawing-info`,
    // the `…-progress` label branch) must not render in any state.
    let canvas_mounted = wait_for(|| {
        wrapper
            .query_selector(".kanji-drawing-canvas")
            .is_ok_and(|el| el.is_some())
    })
    .await;
    assert!(
        canvas_mounted,
        "the drawing canvas must render; DOM: {}",
        wrapper.inner_html()
    );

    let settled = wait_for(|| {
        let label = wrapper.query_selector(".kanji-drawing-info");
        let stage = wrapper.query_selector(".kanji-drawing-stage");
        label.ok().flatten().is_none() && stage.ok().flatten().is_none()
    })
    .await;
    assert!(
        settled,
        "no stroke-progress label or stage wrapper may render; DOM: {}",
        wrapper.inner_html()
    );

    // uwuwu#2253 controls contract (same mount, art resolved): the
    // instruction line renders, Clear starts disabled (nothing to
    // clear yet), Hint is available immediately (it shows the whole
    // outline before the first stroke), and there is no Skip button
    // because this mount passes no `on_skip` prop.
    // Existence alone is not enough: the buttons render before the
    // art resolves (Hint disabled while loading), so readiness is
    // "Hint enabled" — exactly the settled state asserted below.
    let controls_ready = wait_for(|| {
        let hint = wrapper.query_selector("[data-testid=\"drawing-hint-btn\"]");
        let clear = wrapper.query_selector("[data-testid=\"drawing-clear-btn\"]");
        let instruction = wrapper.query_selector(".kanji-drawing-instruction");
        let hint_enabled = matches!(&hint, Ok(Some(el)) if !el
            .dyn_ref::<web_sys::HtmlButtonElement>()
            .is_some_and(|btn| btn.disabled()));
        hint_enabled && matches!(clear, Ok(Some(_))) && matches!(instruction, Ok(Some(_)))
    })
    .await;
    assert!(
        controls_ready,
        "instruction, Clear and Hint controls must render; DOM: {}",
        wrapper.inner_html()
    );

    let hint_btn = wrapper
        .query_selector("[data-testid=\"drawing-hint-btn\"]")
        .unwrap()
        .expect("hint button");
    assert!(
        !hint_btn
            .dyn_ref::<web_sys::HtmlButtonElement>()
            .expect("hint is a button")
            .disabled(),
        "Hint must be enabled right after the art resolves"
    );
    let clear_btn = wrapper
        .query_selector("[data-testid=\"drawing-clear-btn\"]")
        .unwrap()
        .expect("clear button");
    assert!(
        clear_btn
            .dyn_ref::<web_sys::HtmlButtonElement>()
            .expect("clear is a button")
            .disabled(),
        "Clear must start disabled: no completed stroke and no draft yet"
    );
    let instruction = wrapper
        .query_selector(".kanji-drawing-instruction")
        .unwrap()
        .expect("instruction line");
    assert!(
        instruction
            .text_content()
            .is_some_and(|text| !text.trim().is_empty()),
        "the instruction line must carry text"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"drawing-skip-btn\"]")
            .unwrap()
            .is_none(),
        "no Skip button without an on_skip prop; DOM: {}",
        wrapper.inner_html()
    );

    purge_kanji_art(&cache, &art_path).await;
    reset_kanji_art_state();
}

/// uwuwu#2253 error branch: when the art cannot load, Clear/Hint have
/// nothing to act on and must not render — but Skip (lesson mount)
/// stays as the only way out of the dead end.
#[wasm_bindgen_test]
async fn drawing_error_keeps_skip_without_clear_or_hint() {
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let cache = open_cache().await;
    let art_path = format!("kanji_animations/{}.svg", urlencoding::encode(KANJI));
    purge_kanji_art(&cache, &art_path).await;

    let executor_wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_to_wrapper(&executor_wrapper, move || {
        view! { <div data-testid="kanji-drawing-test-executor"></div> }.into_any()
    });

    let skipped = RwSignal::new(false);
    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        let on_skip = Callback::new(move |_: ()| skipped.set(true));
        view! {
            <KanjiDrawingPractice
                kanji={KANJI.to_string()}
                test_id="drawing"
                on_skip=on_skip
            />
        }
        .into_any()
    });

    let error_shown = wait_for(|| {
        wrapper
            .query_selector(".kanji-drawing-error")
            .is_ok_and(|el| el.is_some())
    })
    .await;
    assert!(
        error_shown,
        "the error branch must render when no art resolves; DOM: {}",
        wrapper.inner_html()
    );
    let skip_shown = wait_for(|| {
        wrapper
            .query_selector("[data-testid=\"drawing-skip-btn\"]")
            .is_ok_and(|el| el.is_some())
    })
    .await;
    assert!(
        skip_shown,
        "Skip must stay visible in the error branch; DOM: {}",
        wrapper.inner_html()
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"drawing-clear-btn\"]")
            .unwrap()
            .is_none()
            && wrapper
                .query_selector("[data-testid=\"drawing-hint-btn\"]")
                .unwrap()
                .is_none(),
        "Clear/Hint must not render in the error branch; DOM: {}",
        wrapper.inner_html()
    );
    assert!(
        wrapper
            .query_selector(".kanji-drawing-instruction")
            .unwrap()
            .is_none(),
        "the instruction line hides in the error branch; DOM: {}",
        wrapper.inner_html()
    );

    wrapper
        .query_selector("[data-testid=\"drawing-skip-btn\"]")
        .unwrap()
        .expect("skip button")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert!(skipped.get(), "clicking Skip must fire on_skip");
}

/// uwuwu#2253 slice 2 red→green carrier: with `large=true` the canvas
/// displays larger than its logical space (and its buffer is 2x), so
/// pointer events arrive in SCREEN coordinates. Drawing the seeded
/// single stroke (`M 20 20 L 80 80` in SVG units) at the screen
/// positions that correspond to it must complete the stroke — the
/// component maps screen → logical before comparing. Without the
/// mapping (raw client offsets) the stroke lands far outside the
/// tolerance band and never counts.
#[wasm_bindgen_test]
async fn drawing_large_display_maps_screen_pointer_to_logical_stroke() {
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let cache = open_cache().await;
    let art_path = format!("kanji_animations/{}.svg", urlencoding::encode(KANJI));
    seed_kanji_art(&cache, &art_path).await;

    let executor_wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_to_wrapper(&executor_wrapper, move || {
        view! { <div data-testid="kanji-drawing-test-executor"></div> }.into_any()
    });

    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        view! {
            <KanjiDrawingPractice
                kanji={KANJI.to_string()}
                test_id="drawing"
                large=true
            />
        }
        .into_any()
    });

    // Art resolved: Hint enabled (the settled state of slice 1).
    let settled = wait_for(|| {
        wrapper
            .query_selector("[data-testid=\"drawing-hint-btn\"]")
            .is_ok_and(|el| {
                el.is_some_and(|hint| {
                    !hint
                        .dyn_ref::<web_sys::HtmlButtonElement>()
                        .is_some_and(|btn| btn.disabled())
                })
            })
    })
    .await;
    assert!(settled, "art must resolve; DOM: {}", wrapper.inner_html());
    // Let the redraw effect store the canvas context.
    for _ in 0..10 {
        tick().await;
    }

    let canvas_el = wrapper
        .query_selector(".kanji-drawing-canvas")
        .unwrap()
        .expect("canvas");
    assert!(
        canvas_el
            .class_name()
            .contains("kanji-drawing-canvas--large"),
        "large=true must apply the large display class; class: {}",
        canvas_el.class_name()
    );
    let canvas = canvas_el
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .expect("canvas element");
    let rect = canvas.get_bounding_client_rect();

    // Screen position of a logical point: invert the mapping the
    // component is required to apply (logical 320 over the rect).
    let screen_of = |logical_x: f64, logical_y: f64| {
        (
            rect.left() + logical_x / 320.0 * rect.width(),
            rect.top() + logical_y / 320.0 * rect.height(),
        )
    };
    let dispatch = |kind: &str, x: f64, y: f64| {
        // `web_sys::PointerEventInit` is not in the workspace feature
        // set, so build a real JS PointerEvent through Reflect — the
        // handler under test receives exactly what a browser sends.
        let window = web_sys::window().expect("window");
        let ctor = js_sys::Reflect::get(
            window.as_ref(),
            &wasm_bindgen::JsValue::from_str("PointerEvent"),
        )
        .expect("PointerEvent constructor")
        .dyn_into::<js_sys::Function>()
        .expect("PointerEvent is a constructor");
        let init = js_sys::Object::new();
        for (key, value) in [
            ("clientX", wasm_bindgen::JsValue::from_f64(x)),
            ("clientY", wasm_bindgen::JsValue::from_f64(y)),
            ("bubbles", wasm_bindgen::JsValue::from_bool(true)),
        ] {
            js_sys::Reflect::set(&init, &wasm_bindgen::JsValue::from_str(key), &value)
                .expect("set init");
        }
        let args = js_sys::Array::new();
        args.push(&wasm_bindgen::JsValue::from_str(kind));
        args.push(&init.into());
        let ev = js_sys::Reflect::construct(&ctor, &args).expect("construct PointerEvent");
        let ev: web_sys::Event = ev.dyn_into().expect("event");
        canvas.dispatch_event(&ev).expect("dispatch");
    };

    // Seeded stroke in logical coordinates: SVG (20,20)→(80,80) scaled
    // by 320/109.
    let scale = 320.0 / 109.0;
    let (x0, y0) = (20.0 * scale, 20.0 * scale);
    let (x1, y1) = (80.0 * scale, 80.0 * scale);
    let steps = 20;
    let (sx, sy) = screen_of(x0, y0);
    dispatch("pointerdown", sx, sy);
    for i in 1..=steps {
        let frac = i as f64 / steps as f64;
        let (sx, sy) = screen_of(x0 + (x1 - x0) * frac, y0 + (y1 - y0) * frac);
        dispatch("pointermove", sx, sy);
    }
    dispatch("pointerup", sx, sy);
    tick().await;

    // Completed: Hint disables, Clear enables, canvas goes inert.
    let completed = wait_for(|| {
        let hint = wrapper.query_selector("[data-testid=\"drawing-hint-btn\"]");
        let clear = wrapper.query_selector("[data-testid=\"drawing-clear-btn\"]");
        let canvas = wrapper.query_selector(".kanji-drawing-canvas");
        let hint_disabled = hint.is_ok_and(|el| {
            el.is_some_and(|b| {
                b.dyn_ref::<web_sys::HtmlButtonElement>()
                    .is_some_and(|btn| btn.disabled())
            })
        });
        let clear_enabled = clear.is_ok_and(|el| {
            el.is_some_and(|b| {
                b.dyn_ref::<web_sys::HtmlButtonElement>()
                    .is_some_and(|btn| !btn.disabled())
            })
        });
        let inert = canvas
            .is_ok_and(|el| el.is_some_and(|c| c.class_name().contains("pointer-events-none")));
        hint_disabled && clear_enabled && inert
    })
    .await;
    assert!(
        completed,
        "the screen-coordinate stroke must complete under large display; DOM: {}",
        wrapper.inner_html()
    );

    purge_kanji_art(&cache, &art_path).await;
    reset_kanji_art_state();
}

/// Builds and dispatches a real JS PointerEvent (see the large-display
/// test for why Reflect instead of web_sys::PointerEventInit).
fn dispatch_pointer(canvas: &web_sys::HtmlCanvasElement, kind: &str, x: f64, y: f64) {
    let window = web_sys::window().expect("window");
    let ctor = js_sys::Reflect::get(
        window.as_ref(),
        &wasm_bindgen::JsValue::from_str("PointerEvent"),
    )
    .expect("PointerEvent constructor")
    .dyn_into::<js_sys::Function>()
    .expect("PointerEvent is a constructor");
    let init = js_sys::Object::new();
    for (key, value) in [
        ("clientX", wasm_bindgen::JsValue::from_f64(x)),
        ("clientY", wasm_bindgen::JsValue::from_f64(y)),
        ("bubbles", wasm_bindgen::JsValue::from_bool(true)),
    ] {
        js_sys::Reflect::set(&init, &wasm_bindgen::JsValue::from_str(key), &value)
            .expect("set init");
    }
    let args = js_sys::Array::new();
    args.push(&wasm_bindgen::JsValue::from_str(kind));
    args.push(&init.into());
    let ev = js_sys::Reflect::construct(&ctor, &args).expect("construct PointerEvent");
    let ev: web_sys::Event = ev.dyn_into().expect("event");
    canvas.dispatch_event(&ev).expect("dispatch");
}

/// Draws the seeded single stroke (`M 20 20 L 80 80`) at the screen
/// positions corresponding to its logical coordinates.
fn draw_seeded_stroke(canvas: &web_sys::HtmlCanvasElement) {
    let rect = canvas.get_bounding_client_rect();
    let screen_of = |logical_x: f64, logical_y: f64| {
        (
            rect.left() + logical_x / 320.0 * rect.width(),
            rect.top() + logical_y / 320.0 * rect.height(),
        )
    };
    let scale = 320.0 / 109.0;
    let (x0, y0) = (20.0 * scale, 20.0 * scale);
    let (x1, y1) = (80.0 * scale, 80.0 * scale);
    let steps = 20;
    let (sx, sy) = screen_of(x0, y0);
    dispatch_pointer(canvas, "pointerdown", sx, sy);
    let (mut sx, mut sy) = (sx, sy);
    for i in 1..=steps {
        let frac = i as f64 / steps as f64;
        (sx, sy) = screen_of(x0 + (x1 - x0) * frac, y0 + (y1 - y0) * frac);
        dispatch_pointer(canvas, "pointermove", sx, sy);
    }
    dispatch_pointer(canvas, "pointerup", sx, sy);
}

fn button_disabled(wrapper: &web_sys::Element, test_id: &str) -> Option<bool> {
    let el = wrapper
        .query_selector(&format!("[data-testid=\"{test_id}\"]"))
        .ok()??;
    el.dyn_ref::<web_sys::HtmlButtonElement>()
        .map(|btn| btn.disabled())
}

/// Result-review round for #2253: the plan's red test enumerated
/// clicks the first implementation's tests never performed. This
/// test clicks Hint (toggle on/off, observed via the Olive variant
/// bound to the toggle state), completes the stroke, then clicks
/// Clear and pins the reset contract: back to stroke one (Hint
/// live, Clear disabled again) and the canvas interactive again.
#[wasm_bindgen_test]
async fn drawing_hint_and_clear_clicks_toggle_and_reset() {
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let cache = open_cache().await;
    let art_path = format!("kanji_animations/{}.svg", urlencoding::encode(KANJI));
    seed_kanji_art(&cache, &art_path).await;

    let executor_wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_to_wrapper(&executor_wrapper, move || {
        view! { <div data-testid="kanji-drawing-test-executor"></div> }.into_any()
    });

    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        view! {
            <KanjiDrawingPractice kanji={KANJI.to_string()} test_id="drawing" />
        }
        .into_any()
    });

    let settled = wait_for(|| button_disabled(&wrapper, "drawing-hint-btn") == Some(false)).await;
    assert!(settled, "art must resolve; DOM: {}", wrapper.inner_html());
    for _ in 0..10 {
        tick().await;
    }

    let click = |test_id: &str| {
        wrapper
            .query_selector(&format!("[data-testid=\"{test_id}\"]"))
            .unwrap()
            .expect("button present")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
    };
    let hint_class = || {
        wrapper
            .query_selector("[data-testid=\"drawing-hint-btn\"]")
            .unwrap()
            .expect("hint button")
            .class_name()
    };

    // Hint toggles on (Olive variant) and back off.
    click("drawing-hint-btn");
    tick().await;
    assert!(
        hint_class().contains("btn-olive"),
        "first Hint click must switch the toggle on; class: {}",
        hint_class()
    );
    click("drawing-hint-btn");
    tick().await;
    assert!(
        !hint_class().contains("btn-olive"),
        "second Hint click must switch the toggle off; class: {}",
        hint_class()
    );

    // Complete the seeded stroke, then Clear must reset to stroke
    // one: Hint live again, Clear disabled again, canvas inert-off.
    let canvas = wrapper
        .query_selector(".kanji-drawing-canvas")
        .unwrap()
        .expect("canvas")
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .expect("canvas element");
    draw_seeded_stroke(&canvas);
    tick().await;
    let completed = wait_for(|| {
        button_disabled(&wrapper, "drawing-hint-btn") == Some(true)
            && button_disabled(&wrapper, "drawing-clear-btn") == Some(false)
    })
    .await;
    assert!(
        completed,
        "the stroke must complete first; DOM: {}",
        wrapper.inner_html()
    );

    click("drawing-clear-btn");
    tick().await;
    let reset = wait_for(|| {
        button_disabled(&wrapper, "drawing-hint-btn") == Some(false)
            && button_disabled(&wrapper, "drawing-clear-btn") == Some(true)
            && wrapper
                .query_selector(".kanji-drawing-canvas")
                .is_ok_and(|el| el.is_some_and(|c| !c.class_name().contains("pointer-events-none")))
    })
    .await;
    assert!(
        reset,
        "Clear click must reset to the first stroke (Hint live, Clear disabled, canvas active); DOM: {}",
        wrapper.inner_html()
    );

    purge_kanji_art(&cache, &art_path).await;
    reset_kanji_art_state();
}
