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

use http::StatusCode;
use scraper::{Html, Selector};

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

/// A substring check for `data-umami-event="download_windows"` also passes on
/// the pre-fix HTML — `attr:data-umami-event="download_windows"` contains it.
/// Parse the rendered page instead: the tracker sees attributes, not bytes,
/// so assert on the parsed attribute set of the real download page.
#[tokio::test]
async fn download_funnel_events_are_real_attributes_the_tracker_can_select() {
    // Arrange: the production router renders the download page.
    let (status, body) = get("/download").await;
    assert_eq!(status, StatusCode::OK);
    let doc = Html::parse_document(&body);

    // Act: what `[data-umami-event]` selects in the browser.
    let selector = Selector::parse("[data-umami-event]").expect("valid selector");
    let rendered: Vec<&str> = doc
        .select(&selector)
        .filter_map(|el| el.value().attr("data-umami-event"))
        .collect();

    // Assert: every funnel event is an attribute, including the badge and
    // RustStore links the coarse substring tests did not enumerate.
    for event in [
        "open_webapp",
        "download_windows",
        "download_appstore",
        "download_android_rustore",
        "download_android",
        "download_linux",
        "download_linux_rpm",
        "download_linux_aur",
    ] {
        assert!(
            rendered.contains(&event),
            "the tracker must see data-umami-event=\"{event}\" on a rendered link"
        );
    }
    for node in doc.tree.nodes() {
        if let Some(el) = node.value().as_element() {
            for (name, _) in el.attrs() {
                assert!(
                    !name.starts_with("attr:"),
                    "literal macro prefix reached the DOM: {name}"
                );
            }
        }
    }
}
