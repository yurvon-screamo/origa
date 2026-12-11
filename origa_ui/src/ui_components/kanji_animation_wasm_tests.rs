#![cfg(all(target_arch = "wasm32", test))]

//! Browser tests for `KanjiAnimation` (uwuwu#2250, срез 3): the stroke
//! diagram must be present in every cycle phase (the blank pause used
//! to hide the SVG for 1500 ms leaving an empty slot), and the error
//! branch must render a text fallback even when the caller passes
//! `fallback=None` — the parent container must not hold the fixed
//! 109x109 glyph square around a text box.
//!
//! Deterministic offline setup follows `kanji_drawing_wasm_tests`:
//! a plausible SVG is seeded into the CDN Cache Storage and the CDN
//! is marked unreachable. Kanji are unique to this file so parallel
//! cache access in the same browser document cannot race on entries.

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;

use crate::loaders::kanji_art_manifest::reset_kanji_art_state;
use crate::repository::cdn_provider::{
    CDN_CACHE_NAME, cdn_cache_url, clear_cdn_unreachable, mark_cdn_unreachable,
};
use crate::ui_components::KanjiAnimation;

wasm_bindgen_test_configure!(run_in_browser);

/// 麗 — unused by the other kanji-art tests (cache-race isolation).
const KANJI_PAUSE: &str = "麗";
/// 鷹 — unused by the other kanji-art tests (cache-race isolation).
const KANJI_ERROR: &str = "鷹";
/// 鶴 — unused by the other kanji-art tests (cache-race isolation).
const KANJI_LOCALE: &str = "鶴";
const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\"><path d=\"M 20 20 L 80 80\" fill=\"none\"/></svg>";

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

fn query(wrapper: &web_sys::Element, selector: &str) -> Option<web_sys::Element> {
    wrapper.query_selector(selector).ok().flatten()
}

/// Пауза цикла анимации не прячет SVG: после фазы показа (1 штрих —
/// около 900 мс) и внутри паузы 1500 мс завершённая схема по-прежнему
/// в DOM с ненулевым боксом; спиннера и фолбэка нет.
#[wasm_bindgen_test]
async fn kanji_animation_pause_keeps_completed_diagram_visible() {
    crate::test_support::inject_app_stylesheet();
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let cache = open_cache().await;
    let art_path = format!("kanji_animations/{}.svg", urlencoding::encode(KANJI_PAUSE));
    seed_kanji_art(&cache, &art_path).await;

    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        view! {
            <KanjiAnimation
                kanji={KANJI_PAUSE.to_string()}
                fallback=None
                test_id="kanji-anim-pause"
            />
        }
        .into_any()
    });

    let svg_seen = crate::test_support::wait_until(
        || query(&wrapper, "[data-testid=\"kanji-anim-pause\"] svg").is_some(),
        50,
        100,
    )
    .await;
    assert!(svg_seen, "seeded art must render the stroke diagram svg");

    // Внутри бывшей паузы: показ 1 штриха ≈ 0.4с + 0.5с запас, пауза
    // начиналась на ≈900 мс; берём точку заметно внутри паузы.
    gloo_timers::future::TimeoutFuture::new(1400).await;
    tick().await;

    let svg = query(&wrapper, "[data-testid=\"kanji-anim-pause\"] svg")
        .expect("svg must remain mounted during the pause phase");
    let rect = svg.get_bounding_client_rect();
    assert!(
        rect.width() > 0.0 && rect.height() > 0.0,
        "the diagram must have a nonzero box during the pause; got {}x{}",
        rect.width(),
        rect.height()
    );
    assert!(
        query(&wrapper, ".kanji-loading").is_none(),
        "no loading state during the pause"
    );
    assert!(
        query(&wrapper, ".kanji-fallback").is_none(),
        "no fallback during the pause"
    );
}

/// Ветка ошибки: CDN недостижим, арт не засеян, вызывающий передал
/// `fallback=None` — компонент обязан показать текстовый фолбэк
/// недоступности анимации, а родитель не держит квадрат 109x109.
#[wasm_bindgen_test]
async fn kanji_animation_error_shows_text_fallback_without_square_parent() {
    crate::test_support::inject_app_stylesheet();
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_with_i18n(&wrapper, move || {
        view! {
            <KanjiAnimation
                kanji={KANJI_ERROR.to_string()}
                fallback=None
                test_id="kanji-anim-error"
            />
        }
        .into_any()
    });

    let fallback_seen =
        crate::test_support::wait_until(|| query(&wrapper, ".kanji-fallback").is_some(), 50, 100)
            .await;
    assert!(
        fallback_seen,
        "error branch must render a text fallback even with fallback=None"
    );

    let fallback = query(&wrapper, ".kanji-fallback").expect("fallback rendered");
    let text = fallback.text_content().unwrap_or_default();
    assert!(
        text.contains("Animation not available")
            || text.contains("Анимация для этого кандзи недоступна"),
        "fallback carries the unavailable-animation text; got: {text}"
    );
    let rect = fallback.get_bounding_client_rect();
    assert!(
        rect.width() > 0.0 && rect.height() > 0.0,
        "fallback text box must be nonzero; got {}x{}",
        rect.width(),
        rect.height()
    );

    let parent = wrapper
        .query_selector("[data-testid=\"kanji-anim-error\"]")
        .ok()
        .flatten()
        .expect("animation container renders");
    let parent_rect = parent.get_bounding_client_rect();
    assert!(
        !(parent_rect.width() == 109.0 && parent_rect.height() == 109.0),
        "parent must not hold the fixed 109x109 glyph square around text fallback; got {}x{}",
        parent_rect.width(),
        parent_rect.height()
    );
    assert!(
        query(&wrapper, ".kanji-loading").is_none(),
        "no loading state after the error settles"
    );
}

/// uwuwu#2250 (tester): фолбэк ветки ошибки — реактивная подпись:
/// смена локали без ремоунта перерисовывает текст недоступности.
#[wasm_bindgen_test]
async fn kanji_animation_error_fallback_follows_locale_switch() {
    use crate::i18n::Locale;
    use crate::test_support::{mount_to_wrapper, provide_i18n};

    crate::test_support::inject_app_stylesheet();
    reset_kanji_art_state();
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let wrapper = crate::test_support::create_wrapper();
    let i18n_cell = std::rc::Rc::new(std::cell::RefCell::new(
        Option::<leptos_i18n::I18nContext<Locale>>::None,
    ));
    let cell_for_mount = std::rc::Rc::clone(&i18n_cell);
    mount_to_wrapper(&wrapper, move || {
        provide_i18n();
        *cell_for_mount.borrow_mut() = Some(crate::i18n::use_i18n());
        view! {
            <KanjiAnimation
                kanji={KANJI_LOCALE.to_string()}
                fallback=None
                test_id="kanji-anim-locale"
            />
        }
        .into_any()
    });

    let fallback_seen =
        crate::test_support::wait_until(|| query(&wrapper, ".kanji-fallback").is_some(), 50, 100)
            .await;
    assert!(fallback_seen, "error branch must render the text fallback");

    let fallback_text = || {
        query(&wrapper, ".kanji-fallback")
            .expect("fallback rendered")
            .text_content()
            .unwrap_or_default()
    };

    let i18n = (*i18n_cell.borrow()).expect("i18n context captured during mount");
    i18n.set_locale(Locale::en);
    tick().await;
    assert_eq!(
        fallback_text(),
        "Animation not available for this kanji",
        "fallback label must follow the en locale without remount"
    );

    i18n.set_locale(Locale::ru);
    tick().await;
    assert_eq!(
        fallback_text(),
        "Анимация для этого кандзи недоступна",
        "fallback label must follow the ru locale without remount"
    );
}
