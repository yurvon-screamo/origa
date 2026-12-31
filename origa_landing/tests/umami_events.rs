//! Declarative Umami events and same-class custom attributes must render as
//! clean DOM attributes — SSR included.
//!
//! Regression for the leptos raw-element `attr:` path (uwuwu#1453): the macro's
//! raw-element branch emits `attr:…` verbatim, so on the landing the whole
//! download funnel (`open_webapp`, `download_*`) rendered attributes the
//! Umami tracker's `[data-umami-event]` selector never matched — the events
//! lived only in the audit's event map, never in real data. The same class
//! broke the font preloads (`attr:as` → literal attribute, browsers discard
//! a preload without `as`) and the locale switcher (`attr:data-locale`).
//! Plain dashed attributes go through the macro's dashed branch and render
//! clean; `as` (a Rust keyword, no dash) goes through the tachys
//! custom-attribute spread.
//!
//! Assertions go through a DOM parser, not byte substrings: the pre-fix
//! `attr:data-umami-event="open_webapp"` contains the string
//! `data-umami-event="open_webapp"`, but the tracker selects attributes.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use http::StatusCode;
use scraper::{Html, Selector};

use common::get;

mod common;

/// What the tracker's `[data-umami-event]` selector sees on the page.
fn rendered_events(doc: &Html) -> Vec<&str> {
    let selector = Selector::parse("[data-umami-event]").expect("valid selector");
    doc.select(&selector)
        .filter_map(|el| el.value().attr("data-umami-event"))
        .collect()
}

fn assert_no_literal_attr_prefixes(doc: &Html) {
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

#[tokio::test]
async fn home_renders_clean_umami_event_attributes() {
    let (status, body) = get("/").await;
    assert_eq!(status, StatusCode::OK);
    let doc = Html::parse_document(&body);
    let events = rendered_events(&doc);

    // Component call-site (`<A>`): `attr:` forwarding worked before the fix —
    // pinned so a macro bump cannot silently regress it.
    assert!(
        events.contains(&"hero_cta_download"),
        "the hero CTA must carry its Umami event"
    );
    // Raw `<a>` element — the regression: rendered as a literal
    // `attr:data-umami-event` before the fix.
    assert!(
        events.contains(&"open_webapp"),
        "the open-webapp link must carry a clean data-umami-event"
    );
}

/// The landing click queue (`src/umami_queue.js`, uwuwu#2594 D-class)
/// must be inlined into the served HTML: without it, a click landing
/// before the tracker executes is lost to the navigation. Presence only —
/// the inline script runs at document parse time while the tracker loads
/// deferred, so tag order is not part of the contract; capture, flush and
/// no-dup behaviour are pinned by `end2end/landing-umami-queue.test.ts`.
#[tokio::test]
async fn home_inlines_umami_click_queue_script() {
    let (status, body) = get("/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains("__umami_landing_queue_installed"),
        "landing HTML must inline the Umami click queue script"
    );
}

#[tokio::test]
async fn download_page_renders_clean_umami_event_attributes() {
    let (status, body) = get("/download").await;
    assert_eq!(status, StatusCode::OK);
    let doc = Html::parse_document(&body);
    let events = rendered_events(&doc);

    // Every funnel event, including the badge and RustStore links the old
    // substring checks did not enumerate.
    for event in [
        "open_webapp",
        "download_windows",
        "download_appstore",
        "download_android_rustore",
        "download_android",
        "download_linux",
        "download_linux_rpm",
    ] {
        assert!(
            events.contains(&event),
            "the tracker must see data-umami-event=\"{event}\" on a rendered link"
        );
    }
}

#[tokio::test]
async fn font_preloads_render_clean_as_attribute() {
    let (status, body) = get("/").await;
    assert_eq!(status, StatusCode::OK);
    let doc = Html::parse_document(&body);
    let selector = Selector::parse("link[rel='preload'][as='font']").expect("valid selector");
    let fonts: Vec<&str> = doc
        .select(&selector)
        .filter_map(|el| el.value().attr("href"))
        .collect();

    // Both preloads need a real as attribute — without it browsers discard
    // the preload and fetch the font twice.
    assert!(
        fonts.iter().any(|href| href.contains("cormorant-garamond")),
        "the Cormorant preload must carry as=\"font\""
    );
    assert!(
        fonts.iter().any(|href| href.contains("noto-sans-latin")),
        "the Noto Sans body preload must carry as=\"font\""
    );
}

#[tokio::test]
async fn locale_links_render_clean_data_locale_attribute() {
    let (status, body) = get("/").await;
    assert_eq!(status, StatusCode::OK);
    let doc = Html::parse_document(&body);
    let selector = Selector::parse("a[data-locale]").expect("valid selector");
    let locales: Vec<&str> = doc
        .select(&selector)
        .filter_map(|el| el.value().attr("data-locale"))
        .collect();

    assert!(
        !locales.is_empty(),
        "locale links need a data-locale attribute"
    );
    assert!(
        locales.iter().all(|code| !code.is_empty()),
        "every data-locale must carry a locale code"
    );
}

/// UM-3138-2/3 (uwuwu#3138): the landing tracker collects Core Web Vitals
/// and JS errors and counts traffic from both production hostnames. The
/// attributes are read off the rendered tag (DOM), not substrings, for the
/// same reason as the regression class above.
#[tokio::test]
async fn landing_tracker_tag_collects_performance_and_errors_on_both_domains() {
    let (status, body) = get("/").await;
    assert_eq!(status, StatusCode::OK);
    let doc = Html::parse_document(&body);
    let selector = Selector::parse("script[src='https://umami.origa.uwuwu.net/script.js']")
        .expect("valid selector");
    let tag = doc
        .select(&selector)
        .next()
        .expect("the landing must render the Umami tracker tag");

    assert_eq!(
        tag.value().attr("data-website-id"),
        Some("57c7d57f-3bd9-48cf-b9ee-ea02c95d967a"),
        "the landing keeps reporting to the existing Origa website"
    );
    assert_eq!(
        tag.value().attr("data-performance"),
        Some("true"),
        "the landing tracker must collect page performance metrics (UM-3138-2)"
    );
    assert_eq!(
        tag.value().attr("data-errors"),
        Some("true"),
        "the landing tracker must collect JavaScript errors (UM-3138-2)"
    );
    let domains = tag
        .value()
        .attr("data-domains")
        .expect("the tracker tag must pin data-domains");
    for host in ["origa.uwuwu.net", "origa.jp"] {
        assert!(
            domains.split(',').any(|d| d.trim() == host),
            "data-domains must include {host}: {domains}"
        );
    }
}

#[tokio::test]
async fn rendered_pages_have_no_literal_attr_prefixes() {
    for path in ["/", "/download"] {
        let (status, body) = get(path).await;
        assert_eq!(status, StatusCode::OK, "{path} must render");
        assert_no_literal_attr_prefixes(&Html::parse_document(&body));
    }
}
