//! Declarative Umami events and same-class custom attributes must render as
//! clean DOM attributes — SSR included.
//!
//! Regression for the leptos raw-element `attr:` path (#1453): the macro's
//! raw-element branch emits `attr:…` verbatim, so on the landing the whole
//! download funnel (`open_webapp`, `download_*`) rendered attributes the
//! Umami tracker's `[data-umami-event]` selector never matched — the events
//! lived only in the audit's event map, never in real data. The same class
//! broke the font preloads (`attr:as` → literal attribute, browsers discard
//! a preload without `as`) and the locale switcher (`attr:data-locale`).
//! Plain dashed attributes go through the macro's dashed branch and render
//! clean; `as` (a Rust keyword, no dash) goes through the tachys
//! custom-attribute spread.

#![cfg(feature = "ssr")]

use common::get;

mod common;

#[tokio::test]
async fn home_renders_clean_umami_event_attributes() {
    let (_, body) = get("/").await;
    // Component call-site (`<A>`): `attr:` forwarding works there and worked
    // before the fix — pinned so a macro bump cannot silently regress it.
    assert!(
        body.contains("data-umami-event=\"hero_cta_download\""),
        "the hero CTA must carry its Umami event"
    );
    // Raw `<a>` element — the regression: rendered as a literal
    // `attr:data-umami-event` before the fix.
    assert!(
        body.contains("data-umami-event=\"open_webapp\""),
        "the open-webapp link must carry a clean data-umami-event"
    );
    assert!(
        !body.contains("attr:data-umami-event"),
        "no literal attr: prefix may reach the HTML — the tracker never matches it"
    );
}

#[tokio::test]
async fn download_page_renders_clean_umami_event_attributes() {
    let (_, body) = get("/download").await;
    assert!(
        body.contains("data-umami-event=\"open_webapp\""),
        "the download hero web-link must carry its Umami event"
    );
    for event in [
        "download_appstore",
        "download_windows",
        "download_linux",
        "download_android",
    ] {
        assert!(
            body.contains(&format!("data-umami-event=\"{event}\"")),
            "download funnel event {event} must render as a clean attribute"
        );
    }
    assert!(
        !body.contains("attr:data-umami-event"),
        "no literal attr: prefix may reach the HTML"
    );
}

#[tokio::test]
async fn font_preloads_render_clean_as_attribute() {
    let (_, body) = get("/").await;
    assert!(
        body.contains("as=\"font\""),
        "font preloads need a real as attribute — without it browsers discard the preload and fetch twice"
    );
    assert!(
        !body.contains("attr:as="),
        "no literal attr:as may reach the HTML"
    );
}

#[tokio::test]
async fn locale_links_render_clean_data_locale_attribute() {
    let (_, body) = get("/").await;
    assert!(
        body.contains("data-locale="),
        "locale switcher links must carry data-locale"
    );
    assert!(
        !body.contains("attr:data-locale"),
        "no literal attr:data-locale may reach the HTML"
    );
}
