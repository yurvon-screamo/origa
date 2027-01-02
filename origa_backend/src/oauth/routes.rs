//! OAuth host routes: the library service passthrough, the cross-origin
//! session bridge, and the JSON consent / connections surface. The
//! browser UI (login, consent, connections screens) lives in the
//! application since task origa#3581; this host only redirects and
//! answers JSON.

mod bridge;
mod consent;
mod passthrough;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};

use super::HostState;
use super::sessions::{SESSION_COOKIE, SESSION_MAX_AGE_SECS, cookie};
use bridge::bridge;
use consent::{connections, consent_submit, revoke_connection};
use passthrough::{passthrough, protected_resource};

pub use consent::approval_decision;

/// The legacy application origin (the TrailBase-hosted UI leg): its
/// builds carry the consent/connections screens too, so CORS answers it
/// next to the canonical application origin (review ux#3581 round 2).
pub(super) const LEGACY_APP_ORIGIN: &str = "https://app.origa.uwuwu.net";

pub fn router(app_origin: &str) -> Router<crate::http::SharedState> {
    use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
    use tower_http::cors::{AllowOrigin, CorsLayer};
    // A malformed configured origin was already refused at startup
    // (config validation in Config::from_env), so this loopback
    // fallback is unreachable in production; it only keeps literal
    // test configs (valid loopback origins) from needing a panic path.
    let origin = HeaderValue::from_str(app_origin)
        .unwrap_or_else(|_| HeaderValue::from_static("http://127.0.0.1:1420"));
    let mut origins = vec![origin];
    if app_origin.trim_end_matches('/') != LEGACY_APP_ORIGIN {
        origins.push(HeaderValue::from_static(LEGACY_APP_ORIGIN));
    }
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);
    Router::new()
        .route("/oauth/session", post(bridge))
        .route("/oauth/consent", post(consent_submit))
        .route("/oauth/connections", get(connections))
        .route("/oauth/connections/revoke", post(revoke_connection))
        .route("/.well-known/oauth-authorization-server", any(passthrough))
        .route(
            "/.well-known/oauth-protected-resource",
            any(protected_resource),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            any(protected_resource),
        )
        .route("/register", any(passthrough))
        .route("/authorize", any(passthrough))
        .route("/token", any(passthrough))
        .route("/revoke", any(passthrough))
        .layer(cors)
}

pub(super) fn redirect(to: &str) -> Response {
    (
        StatusCode::SEE_OTHER,
        [(axum::http::header::LOCATION, to.to_string())],
        "",
    )
        .into_response()
}

pub(super) fn set_cookie(issuer: &str, name: &str, value: &str) -> String {
    let secure = if issuer.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{name}={value}; HttpOnly; Path=/; SameSite=Lax; Max-Age={SESSION_MAX_AGE_SECS}{secure}"
    )
}

pub(super) fn cookie_header(issuer: &str, name: &str, value: &str) -> axum::http::HeaderValue {
    axum::http::HeaderValue::from_str(&set_cookie(issuer, name, value))
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("origa_session=; Path=/"))
}

/// The signed-in TrailBase user id of the browser session, if any.
pub(super) fn session_subject(state: &Arc<HostState>, headers: &HeaderMap) -> Option<String> {
    let sid = cookie(headers, SESSION_COOKIE)?;
    state.sessions.subject(&sid)
}

/// Client IP for the rate limit: the first hop of X-Forwarded-For (Railway
/// sets it), else a shared bucket.
pub(super) fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|ip| ip.trim().to_string())
        .filter(|ip| !ip.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// How long a client name stays in the memo of the consent page.
pub(super) const CLIENT_NAME_TTL: Duration = Duration::from_secs(600);

pub(crate) fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            },
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
