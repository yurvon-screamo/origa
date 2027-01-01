//! OAuth host routes: the library service passthrough, the login pages and
//! callbacks, the consent submit and the connections page.

use super::HostState;
use super::pages::{Lang, connections_page, consent_page, login_page};
use super::sessions::{
    Decision, PENDING_COOKIE, SESSION_COOKIE, Sessions, approval_key, cookie, sanitize_next,
};
use crate::trailbase::TrailBaseError;
use crate::trailbase::jwt::encode_base64url;
use axum::Json;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use oauth_as::http::ApprovalDecision;
use oauth_as::{ApprovalRequest, Storage};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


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

/// Protected-resource metadata (RFC 9728): the MCP resource and its
/// authorization server. Root and the /mcp suffix serve one document.
async fn protected_resource(State(app): State<crate::http::SharedState>) -> Response {
    let mut doc = oauth_as::resource_metadata::ProtectedResourceConfig::new(
        app.oauth.issuer.clone() + "/mcp",
        app.oauth.issuer.clone(),
    );
    doc.scopes_supported = Some(
        super::SCOPES
            .iter()
            .map(|scope| scope.to_string())
            .collect(),
    );
    Json(oauth_as::resource_metadata::ProtectedResourceMetadata::from_config(&doc)).into_response()
}

fn redirect(to: &str) -> Response {
    (
        StatusCode::SEE_OTHER,
        [(axum::http::header::LOCATION, to.to_string())],
        "",
    )
        .into_response()
}

fn html(body: String) -> Response {
    (
        StatusCode::OK,
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
        body,
    )
        .into_response()
}

fn set_cookie(issuer: &str, name: &str, value: &str) -> String {
    let secure = if issuer.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!("{name}={value}; HttpOnly; Path=/; SameSite=Lax; Max-Age=86400{secure}")
}

fn cookie_header(issuer: &str, name: &str, value: &str) -> axum::http::HeaderValue {
    axum::http::HeaderValue::from_str(&set_cookie(issuer, name, value))
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("origa_session=; Path=/"))
}

/// The signed-in TrailBase user id of the browser session, if any.
fn session_subject(state: &Arc<HostState>, headers: &HeaderMap) -> Option<String> {
    let sid = cookie(headers, SESSION_COOKIE)?;
    state.sessions.subject(&sid)
}



/// How long a client name stays in the memo of the consent page.
const CLIENT_NAME_TTL: Duration = Duration::from_secs(600);


async fn login_form(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    // Already signed in: go straight to the return target.
    if let Some(sid) = cookie(&headers, SESSION_COOKIE) {
        if state.sessions.subject(&sid).is_some() {
            return redirect(&sanitize_next(query.get("next").map(String::as_str)));
        }
    }
    let next = sanitize_next(query.get("next").map(String::as_str));
    html(login_page(lang, &next, None))
}




fn pkce_verifier() -> String {
    let mut bytes = [0u8; 32];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut bytes);
    encode_base64url(&bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    encode_base64url(&Sha256::digest(verifier.as_bytes()))
}


