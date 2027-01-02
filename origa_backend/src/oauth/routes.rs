//! OAuth host routes: the library service passthrough, the login pages and
//! callbacks, the consent submit and the connections page.

mod consent;
mod login;
mod passthrough;
mod provider;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};

use super::HostState;
use super::sessions::{SESSION_COOKIE, cookie};
use consent::{connections, consent_submit, revoke_connection};
use login::{login_form, login_submit};
use passthrough::{passthrough, protected_resource};
use provider::{provider_start, trailbase_callback};

pub use consent::approval_decision;

pub fn router() -> Router<crate::http::SharedState> {
    Router::new()
        .route("/oauth/login", get(login_form).post(login_submit))
        .route("/oauth/provider/{provider}", get(provider_start))
        .route("/oauth/trailbase/callback", get(trailbase_callback))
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
}

pub(super) fn redirect(to: &str) -> Response {
    (
        StatusCode::SEE_OTHER,
        [(axum::http::header::LOCATION, to.to_string())],
        "",
    )
        .into_response()
}

pub(super) fn html(body: String) -> Response {
    (
        StatusCode::OK,
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
        body,
    )
        .into_response()
}

pub(super) fn set_cookie(issuer: &str, name: &str, value: &str) -> String {
    let secure = if issuer.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!("{name}={value}; HttpOnly; Path=/; SameSite=Lax; Max-Age=86400{secure}")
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
