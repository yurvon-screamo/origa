//! The main landing domain in the crawler-facing files (origa#3235,
//! JP-3235-1). The soft fallback sends `origa.uwuwu.net` to `origa.jp`
//! (`tests/legacy_host.rs`); this file pins the other half: what the
//! crawlers read on the main host names only `origa.jp`, so an old link
//! cannot be re-learned from `robots.txt`, `llms.txt` or the sitemap.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::body::Body;
use http::{Request, StatusCode, header::HOST};
use http_body_util::BodyExt;
use tower::ServiceExt;

mod common;

const MAIN: &str = "origa.jp";
const LEGACY: &str = "origa.uwuwu.net";

async fn body_on_main_host(uri: &str) -> String {
    let response = common::test_router()
        .oneshot(
            Request::builder()
                .uri(uri)
                .header(HOST, MAIN)
                .body(Body::empty())
                .expect("valid request"),
        )
        .await
        .expect("router responded");
    assert_eq!(response.status(), StatusCode::OK, "{uri}");
    let bytes = response.into_body().collect().await.expect("body");
    String::from_utf8(bytes.to_bytes().to_vec()).expect("{uri} is UTF-8")
}

#[tokio::test]
async fn robots_txt_names_only_the_main_domain() {
    let robots = body_on_main_host("/robots.txt").await;
    assert!(!robots.contains(LEGACY), "robots.txt still names {LEGACY}");
    let sitemap_line = robots
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with("sitemap:"))
        .expect("robots.txt declares a sitemap");
    assert_eq!(sitemap_line, "Sitemap: https://origa.jp/sitemap.xml");
}

#[tokio::test]
async fn llms_txt_names_only_the_main_domain() {
    let llms = body_on_main_host("/llms.txt").await;
    assert!(!llms.contains(LEGACY), "llms.txt still names {LEGACY}");
    assert!(
        llms.contains("https://origa.jp/"),
        "llms.txt lost its link to the main domain"
    );
}

#[tokio::test]
async fn sitemap_urls_are_all_on_the_main_domain() {
    let sitemap = body_on_main_host("/sitemap.xml").await;
    assert!(
        !sitemap.contains(LEGACY),
        "sitemap.xml still names {LEGACY}"
    );
    let locs: Vec<&str> = sitemap
        .match_indices("<loc>")
        .map(|(at, _)| {
            let start = at + "<loc>".len();
            let end = sitemap[start..].find("</loc>").expect("<loc> is closed") + start;
            &sitemap[start..end]
        })
        .collect();
    assert!(locs.len() > 100, "sitemap looks truncated: {}", locs.len());
    for loc in &locs {
        let Some(rest) = loc.strip_prefix("https://origa.jp") else {
            panic!("a sitemap URL is off the main domain: {loc}");
        };
        assert!(rest.is_empty() || rest.starts_with('/'), "{loc}");
    }
    let alternates = sitemap.matches("hreflang").count();
    assert!(alternates > 0, "sitemap lost its hreflang alternates");
    assert!(
        !sitemap.contains(&format!("href=\"https://{LEGACY}")),
        "an hreflang alternate points at {LEGACY}"
    );
}
