//! Provider start and the TrailBase callback: PKCE pair, redirect to
//! the provider, code exchange on return.

use super::super::pages::{Lang, login_page};
use super::super::sessions::{PENDING_COOKIE, SESSION_COOKIE, cookie, sanitize_next};
use super::{cookie_header, html, redirect};

use crate::trailbase::jwt::encode_base64url;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub(super) async fn provider_start(
    State(app): State<crate::http::SharedState>,
    Path(provider): Path<String>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    if !matches!(provider.as_str(), "google" | "apple" | "yandex") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let next = sanitize_next(query.get("next").map(String::as_str));
    let verifier = pkce_verifier();
    let challenge = pkce_challenge(&verifier);
    let pending = state.sessions.start_pending(verifier, next);
    let callback = format!("{}/oauth/trailbase/callback", state.issuer);
    let url = state
        .trailbase
        .oauth_login_url(&provider, &callback, &challenge);
    let _ = (headers, query);
    let mut response = redirect(&url);
    response.headers_mut().insert(
        axum::http::header::SET_COOKIE,
        cookie_header(&state.issuer, PENDING_COOKIE, &pending),
    );
    response
}

pub(super) async fn trailbase_callback(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    if let Some(error) = query.get("error").filter(|e| !e.is_empty()) {
        tracing::warn!(error, "provider login refused");
        let next = sanitize_next(None);
        return html(login_page(lang, &next, Some("provider_refused")));
    }
    let Some(code) = query.get("code").cloned() else {
        let next = sanitize_next(None);
        return html(login_page(lang, &next, Some("provider_no_code")));
    };
    let Some(pending) =
        cookie(&headers, PENDING_COOKIE).and_then(|id| state.sessions.take_pending(&id))
    else {
        let next = sanitize_next(None);
        return html(login_page(lang, &next, Some("login_expired")));
    };
    match state
        .trailbase
        .exchange_code(&code, &pending.verifier)
        .await
    {
        Ok(session) => {
            if let Err(e) = state.session_store.save(&session).await {
                tracing::warn!(error = %e, "storing the TrailBase session failed");
                return html(login_page(lang, &pending.next, Some("login_failed")));
            }
            let sid = state.sessions.create(session.claims.sub.clone());
            let mut response = redirect(&pending.next);
            response.headers_mut().insert(
                axum::http::header::SET_COOKIE,
                cookie_header(&state.issuer, SESSION_COOKIE, &sid),
            );
            response
        },
        Err(e) => {
            tracing::warn!(error = %e, "TrailBase code exchange failed");
            html(login_page(lang, &pending.next, Some("login_failed")))
        },
    }
}

pub(super) fn pkce_verifier() -> String {
    let mut bytes = [0u8; 32];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut bytes);
    encode_base64url(&bytes)
}

pub(super) fn pkce_challenge(verifier: &str) -> String {
    encode_base64url(&Sha256::digest(verifier.as_bytes()))
}
