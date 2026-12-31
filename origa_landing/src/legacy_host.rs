//! Soft fallback of the previous landing domain (origa#3235, JP-3235-2).
//!
//! `origa.jp` is the main landing domain. `origa.uwuwu.net` keeps answering so
//! that old links keep working: `GET` and `HEAD` requests that arrive with
//! `Host: origa.uwuwu.net` get a `301` to the same path and query on
//! `origa.jp`. Other methods pass through (a `301` may drop a request body),
//! and any other `Host` (including `localhost` in development and tests) is
//! not touched. The old name stays a plain CNAME to this same service, so the
//! redirect lives here and not in an edge proxy.

use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use http::header::{CACHE_CONTROL, HOST, LOCATION};
use http::{HeaderValue, Request, StatusCode};

/// The previous landing domain: requests with this `Host` are redirected.
pub(crate) const LEGACY_LANDING_HOST: &str = "origa.uwuwu.net";

/// The main landing domain: the target of the redirect.
pub(crate) const LANDING_HOST: &str = "origa.jp";

/// Same policy as the other permanent redirects in `server`
/// (`strip_trailing_slash`, the legacy article slug): a 24h cache lets the
/// edge answer without re-hitting origin on every crawl.
const REDIRECT_CACHE: &str = "public, max-age=86400";

/// Build the `Location` for the fallback redirect: the target keeps the path
/// and the query of the request, only the host changes.
pub(crate) fn legacy_redirect_location(host: &str, path_and_query: &str) -> Option<String> {
    // A `Host` with an explicit port (`origa.uwuwu.net:443`) is the same
    // name; anything else, subdomains included, is not redirected.
    let host = host.rsplit_once(':').map_or(host, |(name, port)| {
        if port.chars().all(|c| c.is_ascii_digit()) && !name.contains(':') {
            name
        } else {
            host
        }
    });
    if host != LEGACY_LANDING_HOST {
        return None;
    }
    let path = if path_and_query.is_empty() {
        "/"
    } else {
        path_and_query
    };
    Some(format!("https://{LANDING_HOST}{path}"))
}

/// True for the methods a `301` is safe for; the others are passed through.
fn is_redirectable(method: &http::Method) -> bool {
    method == http::Method::GET || method == http::Method::HEAD
}

/// Middleware: 301 from the previous landing domain to the main one.
///
/// Sits outside `strip_trailing_slash` so that the cached redirect of an old
/// link always points at the main domain, never at the old one. Inside
/// `security_headers`, so the redirect carries the same headers as a page.
pub(crate) async fn redirect_legacy_host(
    request: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let host = request
        .headers()
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let target = legacy_redirect_location(
        host,
        request.uri().path_and_query().map_or("", |pq| pq.as_str()),
    );
    match target {
        Some(location) if is_redirectable(request.method()) => {
            // `Redirect::permanent` is 308; the contract asks for 301. The
            // target is built from the request Host: bytes that are not a
            // valid header value never become a redirect, the request is
            // served as is instead of a panic in the SSR worker.
            match HeaderValue::from_str(&location) {
                Ok(value) => {
                    let mut response =
                        (StatusCode::MOVED_PERMANENTLY, [(LOCATION, value)]).into_response();
                    response
                        .headers_mut()
                        .insert(CACHE_CONTROL, HeaderValue::from_static(REDIRECT_CACHE));
                    response
                },
                Err(error) => {
                    tracing::warn!(%error, %location, "legacy host redirect target is not a valid header");
                    next.run(request).await
                },
            }
        },
        _ => next.run(request).await,
    }
}

#[cfg(test)]
mod tests {
    use super::{LANDING_HOST, legacy_redirect_location};

    #[test]
    fn legacy_host_redirects_keeping_path_and_query() {
        assert_eq!(
            legacy_redirect_location("origa.uwuwu.net", "/docs/fsrs?x=1").as_deref(),
            Some("https://origa.jp/docs/fsrs?x=1")
        );
        assert_eq!(
            legacy_redirect_location("origa.uwuwu.net", "/").as_deref(),
            Some("https://origa.jp/")
        );
        assert_eq!(
            legacy_redirect_location("origa.uwuwu.net", "").as_deref(),
            Some("https://origa.jp/")
        );
    }

    #[test]
    fn other_hosts_are_left_alone() {
        assert_eq!(
            legacy_redirect_location("origa.uwuwu.net:443", "/docs").as_deref(),
            Some("https://origa.jp/docs")
        );
        for host in ["origa.jp", "www.origa.uwuwu.net", "localhost:3000", ""] {
            assert_eq!(legacy_redirect_location(host, "/docs"), None, "{host}");
        }
        assert_ne!(LANDING_HOST, "origa.uwuwu.net");
    }
}
