//! The login pages: the form render and the credential submit.

use super::super::pages::{Lang, login_page};
use super::super::sessions::{SESSION_COOKIE, cookie, sanitize_next};
use super::{cookie_header, html, redirect};
use crate::trailbase::TrailBaseError;

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Response;

use std::collections::HashMap;

pub(super) async fn login_form(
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

pub(super) async fn login_submit(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    let next = sanitize_next(form.get("next").map(String::as_str));
    let email = form.get("email").cloned().unwrap_or_default();
    let password = form.get("password").cloned().unwrap_or_default();
    let mut registered = false;
    if form.get("action").map(String::as_str) == Some("register") {
        // Password sign-up, proxied into TrailBase; the account is created
        // here, inside the connection (MCP-3165-1).
        if let Err(e) = state.trailbase.register_password(&email, &password).await {
            return html(login_page(lang, &next, Some(register_failed_key(&e))));
        }
        registered = true;
    }
    match state.trailbase.login_password(&email, &password).await {
        Ok(session) => {
            if let Err(e) = state.session_store.save(&session).await {
                tracing::warn!(error = %e, "storing the TrailBase session failed");
                return html(login_page(lang, &next, Some("login_failed")));
            }
            let sid = state.sessions.create(session.claims.sub.clone());
            let mut response = redirect(&next);
            response.headers_mut().insert(
                axum::http::header::SET_COOKIE,
                cookie_header(&state.issuer, SESSION_COOKIE, &sid),
            );
            response
        },
        Err(TrailBaseError::Status { status: 401, .. }) => {
            // A fresh sign-up that cannot log in yet: the upstream wants the
            // email confirmed first, the password is not to blame. A plain
            // sign-in failure cannot tell a wrong password from an
            // unconfirmed email (the upstream answers both with the same
            // empty 401), so the page names both.
            let key = if registered {
                "register_confirm_email"
            } else {
                "login_failed_or_unconfirmed"
            };
            html(login_page(lang, &next, Some(key)))
        },
        Err(e) => {
            tracing::warn!(error = %e, "TrailBase password login failed");
            html(login_page(lang, &next, Some("login_failed")))
        },
    }
}

/// The message key (landing canon `strings.json`) for a refused sign-up.
pub(super) fn register_failed_key(error: &TrailBaseError) -> &'static str {
    match error {
        TrailBaseError::Status { status: 409, .. } => "register_exists",
        _ => "register_unavailable",
    }
}
