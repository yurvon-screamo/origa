//! Soft fallback of the previous landing domain (origa#3235, JP-3235-2).
//!
//! Behaviour under test: a `GET`/`HEAD` that arrives with
//! `Host: origa.uwuwu.net` gets `301 Moved Permanently` to the same path and
//! query on `origa.jp`, cached for a day like the other permanent redirects.
//! Other methods pass through, other hosts are not redirected.
//!
//! Layer order is part of the contract: the redirect sits outside
//! `strip_trailing_slash`, so an old link with a trailing slash goes straight
//! to `origa.jp` and never to a day-cached redirect back to the old host.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::body::Body;
use http::StatusCode;
use http::header::{CACHE_CONTROL, HOST, LOCATION};
use http::{Method, Request};
use tower::ServiceExt;

mod common;

async fn send(
    host: &str,
    method: Method,
    uri: &str,
) -> (StatusCode, Option<String>, Option<String>) {
    let response = common::test_router()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header(HOST, host)
                .body(Body::empty())
                .expect("valid request"),
        )
        .await
        .expect("router responded");

    let status = response.status();
    let location = response
        .headers()
        .get(LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let cache_control = response
        .headers()
        .get(CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    (status, location, cache_control)
}

const LEGACY: &str = "origa.uwuwu.net";
const REDIRECT_CACHE: &str = "public, max-age=86400";

#[tokio::test]
async fn legacy_host_redirects_docs_path_to_the_main_domain() {
    let (status, location, cache) = send(LEGACY, Method::GET, "/docs").await;
    assert_eq!(status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(location.as_deref(), Some("https://origa.jp/docs"));
    assert_eq!(cache.as_deref(), Some(REDIRECT_CACHE));
}

#[tokio::test]
async fn legacy_host_redirect_keeps_path_and_query() {
    let (status, location, _) =
        send(LEGACY, Method::GET, "/ru/blog/some-post?utm=a%20b&page=2").await;
    assert_eq!(status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(
        location.as_deref(),
        Some("https://origa.jp/ru/blog/some-post?utm=a%20b&page=2")
    );
}

#[tokio::test]
async fn legacy_host_redirects_the_root_and_crawl_files() {
    for uri in ["/", "/sitemap.xml", "/robots.txt"] {
        let (status, location, _) = send(LEGACY, Method::GET, uri).await;
        assert_eq!(status, StatusCode::MOVED_PERMANENTLY, "{uri}");
        assert_eq!(
            location.as_deref(),
            Some(format!("https://origa.jp{uri}").as_str())
        );
    }
}

/// The redirect must run before `strip_trailing_slash`: with the layers
/// swapped, `/docs/` on the old host answers `308` to
/// `origa.uwuwu.net/docs` (cached for a day) and never reaches the `301`.
#[tokio::test]
async fn legacy_host_redirect_runs_before_the_trailing_slash_strip() {
    for uri in ["/docs/", "/ru/blog/"] {
        let (status, location, cache) = send(LEGACY, Method::GET, uri).await;
        assert_eq!(status, StatusCode::MOVED_PERMANENTLY, "{uri}");
        assert_eq!(
            location.as_deref(),
            Some(format!("https://origa.jp{uri}").as_str())
        );
        assert_eq!(cache.as_deref(), Some(REDIRECT_CACHE), "{uri}");
    }
}

/// `Host` may carry the default port explicitly: same name, same redirect.
#[tokio::test]
async fn legacy_host_with_explicit_port_redirects() {
    let (status, location, _) = send("origa.uwuwu.net:443", Method::GET, "/terms").await;
    assert_eq!(status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(location.as_deref(), Some("https://origa.jp/terms"));
}

#[tokio::test]
async fn legacy_host_redirects_head_like_get() {
    let (status, location, _) = send(LEGACY, Method::HEAD, "/download").await;
    assert_eq!(status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(location.as_deref(), Some("https://origa.jp/download"));
}

#[tokio::test]
async fn legacy_host_passes_other_methods_through() {
    for method in [Method::POST, Method::PUT, Method::OPTIONS] {
        let (status, location, _) = send(LEGACY, method.clone(), "/").await;
        assert_ne!(status, StatusCode::MOVED_PERMANENTLY, "{method}");
        assert!(location.is_none(), "{method} must not be redirected");
    }
}

#[tokio::test]
async fn main_host_and_other_hosts_are_not_redirected() {
    // `None` = no `Host` header at all (how the other integration tests call
    // the router); the rest cover the main domain, local development and
    // foreign hosts.
    for host in [
        Some("origa.jp"),
        Some("localhost:3000"),
        Some("www.origa.uwuwu.net"),
        Some("staging.example.com"),
        None,
    ] {
        let mut builder = Request::builder().uri("/");
        if let Some(host) = host {
            builder = builder.header(HOST, host);
        }
        let response = common::test_router()
            .oneshot(builder.body(Body::empty()).expect("valid request"))
            .await
            .expect("router responded");
        let label = host.unwrap_or("<no Host>");
        assert_eq!(response.status(), StatusCode::OK, "{label}");
        assert!(!response.headers().contains_key(LOCATION), "{label}");
    }
}
