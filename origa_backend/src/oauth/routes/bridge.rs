//! The cross-origin session bridge: validate the bearer subject and
//! hand the browser session to the application origin.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use super::super::HostState;
use super::super::sessions::SESSION_COOKIE;
use super::{cookie_header, redirect};
use crate::trailbase::jwt::JwtClaims;

pub(super) fn path_of(value: &str) -> &str {
    value.split(['?', '#']).next().unwrap_or(value)
}

pub(super) fn bridge_next(issuer: &str, app_url: &str, next: Option<&str>) -> String {
    let fallback = format!("{app_url}/connections");
    let Some(next) = next.filter(|v| !v.is_empty()) else {
        return fallback;
    };
    if next.starts_with('/') && !next.starts_with("//") && !next.contains('\\') {
        return if path_of(next) == "/authorize" {
            next.to_string()
        } else {
            fallback
        };
    }
    match next.strip_prefix(issuer) {
        Some(rest) if path_of(rest) == "/authorize" => next.to_string(),
        _ => fallback,
    }
}

pub(super) fn bearer_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::to_string)
}

pub(super) fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "unauthorized" })),
    )
        .into_response()
}

/// Validates the caller's access token WITHOUT spending anything: one
/// records read at TrailBase with the bearer itself. TrailBase verifies
/// the token signature on that call, so a forged token is refused there;
/// an empty list (no learning row yet) is a successful authentication.
/// The caller's refresh token is never presented — TrailBase rotates it
/// on every `/refresh`, so a validation refresh would strand the
/// application's own session (the application's refresh is single-flight
/// behind its RefreshGate; a backend-side spend breaks it, review high).
pub(super) async fn validate_subject(
    state: &Arc<HostState>,
    headers: &HeaderMap,
) -> Result<String, Response> {
    let Some(token) = bearer_token(headers) else {
        return Err(unauthorized());
    };
    let claims = match JwtClaims::decode(&token) {
        Ok(claims) => claims,
        Err(_) => return Err(unauthorized()),
    };
    match state.trailbase.records(&token).fetch(&claims.sub).await {
        Ok(_) => Ok(claims.sub),
        Err(e) => {
            tracing::warn!(error = %e, "access token validation refused");
            Err(unauthorized())
        },
    }
}

/// The cross-origin session bridge: a top-level form POST from the
/// application login carrying the TrailBase token pair. The response
/// plants this host's first-party session cookie and navigates to the
/// validated `next`. The access token is validated by a records read
/// (no refresh spend — see `validate_subject`); the supplied pair is
/// then dropped — the backend's MCP work runs on its own service
/// session, never on the caller's chain.
pub(super) async fn bridge(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    // Login CSRF guard: browsers always send Origin on a cross-origin
    // POST, and only the two web application origins may plant a
    // session in this browser. A missing Origin is a deliberate pass
    // for non-browser clients (tests, curl) — no browser form POST can
    // omit it, so the guard keeps its teeth where it matters.
    if let Some(origin) = headers
        .get(axum::http::header::ORIGIN)
        .and_then(|v| v.to_str().ok())
    {
        if origin != state.app_url && origin != super::LEGACY_APP_ORIGIN {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    let login_url = format!("{}/login", state.app_url);
    let next = bridge_next(
        &state.issuer,
        &state.app_url,
        form.get("next").map(String::as_str),
    );
    let Some(auth_token) = form.get("auth_token").cloned() else {
        return redirect(&login_url);
    };
    let claims = match JwtClaims::decode(&auth_token) {
        Ok(claims) => claims,
        Err(_) => return redirect(&login_url),
    };
    if state
        .trailbase
        .records(&auth_token)
        .fetch(&claims.sub)
        .await
        .is_err()
    {
        tracing::warn!("bridge access token validation refused");
        return redirect(&login_url);
    }
    // The supplied pair is validated and dropped: storing the
    // application's refresh token would make this backend a second
    // owner of a rotating chain (review high, round 2). The backend's
    // learning tools act through its own service session instead.
    let sid = state.sessions.create(claims.sub.clone());
    let mut response = redirect(&next);
    response.headers_mut().insert(
        axum::http::header::SET_COOKIE,
        cookie_header(&state.issuer, SESSION_COOKIE, &sid),
    );
    response
}
