//! Consent submit, the approval decision, and the connections page.

use super::super::HostState;
use super::super::pages::{Lang, connections_page, consent_page};
use super::super::sessions::{
    Decision, SESSION_COOKIE, Sessions, approval_key, cookie, sanitize_next,
};
use super::{CLIENT_NAME_TTL, html, redirect};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use oauth_as::ApprovalRequest;
use oauth_as::Storage;
use oauth_as::http::ApprovalDecision;

use std::collections::HashMap;
use std::sync::Arc;

/// The consent decision: a one-shot approval recorded by the consent page
/// wins; a remembered consent that already covers the request approves;
/// anything else renders the consent page.
pub fn approval_decision(host: &Arc<HostState>, req: &ApprovalRequest<'_>) -> ApprovalDecision {
    let sessions: &Sessions = &host.sessions;
    let key = approval_key(req.client_id.as_str(), &req.scope.to_string());
    let Some(sid) = cookie(req.headers, SESSION_COOKIE) else {
        return ApprovalDecision::Deny;
    };
    if let Some(decision) = sessions.take_approval(&sid, &key) {
        return match decision {
            Decision::Deny => ApprovalDecision::Deny,
            Decision::Approve => ApprovalDecision::Approve,
            Decision::Remember => ApprovalDecision::ApproveAndRemember,
        };
    }
    if let Some(remembered) = req.remembered {
        if remembered.covers(
            req.scope,
            req.resource,
            oauth_as::consent::RequestedDetails::none(),
        ) {
            return ApprovalDecision::Approve;
        }
    }
    let csrf = sessions.csrf(&sid).unwrap_or_default();
    let lang = Lang::from_headers(req.headers);
    // The client is shown by its registered name (read from the store on
    // this request), the id stays for reference.
    let client_id = req.client_id.as_str().to_string();
    let client_name = host
        .client_names
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&client_id)
        .filter(|(at, _)| at.elapsed() < CLIENT_NAME_TTL)
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| client_id.clone());
    let page = consent_page(
        lang,
        req.client_id.as_str(),
        &client_name,
        &req.scope.to_string(),
        &req.uri.to_string(),
        &csrf,
    );
    let response = http::Response::builder()
        .header(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(oauth_as::http::Body::from(page.into_bytes()))
        .unwrap_or_else(|_| http::Response::new(oauth_as::http::Body::empty()));
    ApprovalDecision::Respond(Box::new(response))
}

pub(super) async fn consent_submit(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let sid = match cookie(&headers, SESSION_COOKIE) {
        Some(sid) => sid,
        None => return redirect("/oauth/login?next=/oauth/connections"),
    };
    let csrf = form.get("csrf").cloned().unwrap_or_default();
    if !state.sessions.valid_csrf(&sid, &csrf) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let decision = match form.get("decision").map(String::as_str) {
        Some("deny") => Decision::Deny,
        Some("remember") => Decision::Remember,
        _ => Decision::Approve,
    };
    let key = approval_key(
        form.get("client_id")
            .map(String::as_str)
            .unwrap_or_default(),
        form.get("scope").map(String::as_str).unwrap_or_default(),
    );
    state.sessions.record_approval(&sid, key, decision);
    let return_to = sanitize_next(form.get("return_to").map(String::as_str));
    redirect(&return_to)
}

pub(super) async fn connections(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    let Some(sid) = cookie(&headers, SESSION_COOKIE) else {
        return redirect("/oauth/login?next=/oauth/connections");
    };
    let Some(subject) = state.sessions.subject(&sid) else {
        return redirect("/oauth/login?next=/oauth/connections");
    };
    let csrf = state.sessions.csrf(&sid).unwrap_or_default();
    let consents = match state.server.store().consents_for_subject(&subject).await {
        Ok(consents) => consents,
        Err(e) => {
            tracing::warn!(error = %e, "listing consents failed");
            Vec::new()
        },
    };
    let mut rows = Vec::new();
    for consent in &consents {
        let name = match state.server.store().get_client(&consent.client_id).await {
            Ok(Some(client)) => client
                .name
                .clone()
                .unwrap_or_else(|| consent.client_id.as_str().to_string()),
            _ => consent.client_id.as_str().to_string(),
        };
        rows.push(super::super::pages::ConnectionRow {
            client_name: name,
            scope: consent.scope.to_string(),
            consent_id: consent.consent_id.to_string(),
            granted_at: chrono::DateTime::<chrono::Utc>::from(consent.granted_at)
                .date_naive()
                .to_string(),
        });
    }
    html(connections_page(lang, &rows, &csrf, None))
}

pub(super) async fn revoke_connection(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let sid = match cookie(&headers, SESSION_COOKIE) {
        Some(sid) => sid,
        None => return redirect("/oauth/login?next=/oauth/connections"),
    };
    let csrf = form.get("csrf").cloned().unwrap_or_default();
    if !state.sessions.valid_csrf(&sid, &csrf) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let consent_id = form.get("consent_id").cloned().unwrap_or_default();
    let now = std::time::SystemTime::now();
    let window = oauth_as::RevocationWindow {
        recorded_at: now,
        until: now + std::time::Duration::from_secs(7 * 24 * 3600),
    };
    if let Err(e) = state
        .server
        .store()
        .revoke_consent(&consent_id, window)
        .await
    {
        tracing::warn!(error = %e, "revoking a consent failed");
    }
    redirect("/oauth/connections")
}
