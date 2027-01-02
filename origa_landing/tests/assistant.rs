//! Integration tests for the `/assistant` page (uwuwu#3500).
//!
//! The page renders the markdown of five locales through `assistant::page_html`
//! and names the MCP endpoint in the `EndpointBox`. The audit found no test
//! for either: a broken locale, unrendered markdown or an endpoint that
//! drifted from `llms.txt` would ship silently. These tests pin the three.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`)
#![allow(clippy::unwrap_used, clippy::expect_used)]
use common::get;
use http::StatusCode;
use origa_landing::assistant::MCP_ENDPOINT;
use origa_landing::content::Locale;

mod common;

const LOCALES: [Locale; 5] = [Locale::En, Locale::Ru, Locale::Ko, Locale::Vi, Locale::Ja];

fn uri(locale: Locale, path: &str) -> String {
    let prefix = locale.path_prefix();
    if prefix.is_empty() {
        path.to_string()
    } else {
        format!("{prefix}{path}")
    }
}

#[tokio::test]
async fn assistant_page_renders_every_locale_with_the_endpoint() {
    for locale in LOCALES {
        let (status, body) = get(&uri(locale, "/assistant")).await;
        assert_eq!(status, StatusCode::OK, "assistant page of {locale:?}");
        assert!(
            body.contains(MCP_ENDPOINT),
            "assistant page of {locale:?} must name the MCP endpoint"
        );
        assert!(
            body.contains("data-copy="),
            "assistant page of {locale:?} must render the endpoint box with its copy button"
        );
        assert!(
            body.contains("<h1") && body.contains("<h2"),
            "assistant page of {locale:?} must carry rendered headings"
        );
        assert!(
            !body.contains("]("),
            "assistant page of {locale:?} has an unrendered markdown link"
        );
    }
}

#[test]
fn assistant_page_html_is_non_empty_for_every_locale() {
    for locale in LOCALES {
        let html = origa_landing::assistant::page_html(locale);
        assert!(
            html.len() > 500,
            "assistant markdown of {locale:?} rendered to {} bytes",
            html.len()
        );
        assert!(
            !html.contains("]("),
            "assistant markdown of {locale:?} left an unrendered link"
        );
    }
}

#[tokio::test]
async fn home_page_endpoint_box_names_the_same_endpoint() {
    let (status, body) = get("/").await;
    assert_eq!(status, StatusCode::OK);
    // The attribute value may or may not be quoted by the renderer.
    let quoted = format!("data-copy=\"{MCP_ENDPOINT}\"");
    assert!(
        body.contains(&format!("data-copy={MCP_ENDPOINT}")) || body.contains(&quoted),
        "the home endpoint box must copy the same MCP endpoint as /assistant"
    );
}

#[test]
fn llms_txt_names_the_same_mcp_endpoint() {
    let text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/public/llms.txt")).unwrap();
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with("- MCP endpoint:"))
        .expect("llms.txt must carry the «- MCP endpoint:» line");
    let named = line.split_once("- MCP endpoint:").unwrap().1.trim();
    assert_eq!(
        named, MCP_ENDPOINT,
        "llms.txt and the landing must name one MCP endpoint"
    );
}
