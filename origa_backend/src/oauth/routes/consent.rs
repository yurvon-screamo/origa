//! Consent submit, the approval decision, and the connections JSON.

use super::super::HostState;
use super::super::sessions::{Decision, SESSION_COOKIE, Sessions, approval_key, cookie};
#[cfg(test)]
use super::bridge::bridge_next;
use super::bridge::validate_subject;
use super::{CLIENT_NAME_TTL, percent_encode, session_subject};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use oauth_as::http::ApprovalDecision;
use oauth_as::{ApprovalRequest, Storage};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

/// The consent decision: a one-shot approval recorded by the consent
/// screen wins; a remembered consent that already covers the request
/// approves; anything else redirects the browser to the application's
/// consent screen.
pub fn approval_decision(host: &Arc<HostState>, req: &ApprovalRequest<'_>) -> ApprovalDecision {
    let sessions: &Sessions = &host.sessions;
    let key = approval_key(req.client_id.as_str(), &req.scope.to_string());
    let Some(sid) = cookie(req.headers, SESSION_COOKIE) else {
        return ApprovalDecision::Deny;
    };
    let Some(subject) = sessions.subject(&sid) else {
        return ApprovalDecision::Deny;
    };
    if let Some(decision) = sessions.take_approval(&subject, &key) {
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
    let location = format!(
        "{}/consent?client_id={}&client_name={}&scope={}&return_to={}",
        host.app_url,
        percent_encode(&client_id),
        percent_encode(&client_name),
        percent_encode(&req.scope.to_string()),
        percent_encode(&req.uri.to_string()),
    );
    let response = http::Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(axum::http::header::LOCATION, location)
        .body(oauth_as::http::Body::empty())
        .unwrap_or_else(|_| http::Response::new(oauth_as::http::Body::empty()));
    ApprovalDecision::Respond(Box::new(response))
}

#[derive(Deserialize)]
pub(super) struct ConsentBody {
    client_id: String,
    scope: String,
    decision: String,
}

pub(super) async fn consent_submit(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Json(body): Json<ConsentBody>,
) -> Response {
    let state = app.oauth.clone();
    let subject = match validate_subject(&state, &headers).await {
        Ok(subject) => subject,
        Err(response) => return response,
    };
    // The approval is read back under the cookie session's subject at
    // /authorize. A different signed-in account (the app session changed
    // while this host's longer-lived cookie did not) would loop
    // authorize -> consent forever, so the mismatch is refused here.
    if let Some(cookie_subject) = session_subject(&state, &headers) {
        if cookie_subject != subject {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": "subject_mismatch" })),
            )
                .into_response();
        }
    }
    let decision = match body.decision.as_str() {
        "deny" => Decision::Deny,
        "once" => Decision::Approve,
        "remember" => Decision::Remember,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "invalid decision" })),
            )
                .into_response();
        },
    };
    let key = approval_key(&body.client_id, &body.scope);
    state.sessions.record_approval(&subject, key, decision);
    Json(json!({ "ok": true })).into_response()
}

pub(super) async fn connections(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
) -> Response {
    let state = app.oauth.clone();
    let subject = match validate_subject(&state, &headers).await {
        Ok(subject) => subject,
        Err(response) => return response,
    };
    let consents = match state.server.store().consents_for_subject(&subject).await {
        Ok(consents) => consents,
        Err(e) => {
            tracing::warn!(error = %e, "listing consents failed");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "consent list unavailable" })),
            )
                .into_response();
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
        rows.push(json!({
            "client_id": consent.client_id.as_str(),
            "client_name": name,
            "scope": consent.scope.to_string(),
            "consent_id": consent.consent_id.to_string(),
            "granted_at": chrono::DateTime::<chrono::Utc>::from(consent.granted_at)
                .date_naive()
                .to_string(),
        }));
    }
    Json(json!({ "connections": rows })).into_response()
}

#[derive(Deserialize)]
pub(super) struct RevokeBody {
    consent_id: String,
}

pub(super) async fn revoke_connection(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Json(body): Json<RevokeBody>,
) -> Response {
    let state = app.oauth.clone();
    let subject = match validate_subject(&state, &headers).await {
        Ok(subject) => subject,
        Err(response) => return response,
    };
    // Ownership: a consent id from somebody else's list is not revoked.
    match state.server.store().consents_for_subject(&subject).await {
        Ok(consents)
            if consents
                .iter()
                .any(|c| *c.consent_id.as_ref() == body.consent_id) => {},
        Ok(_) => {
            return (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response();
        },
        Err(e) => {
            tracing::warn!(error = %e, "checking consent ownership failed");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "revoke failed" })),
            )
                .into_response();
        },
    }
    let now = std::time::SystemTime::now();
    let window = oauth_as::RevocationWindow {
        recorded_at: now,
        until: now + Duration::from_secs(7 * 24 * 3600),
    };
    if let Err(e) = state
        .server
        .store()
        .revoke_consent(&body.consent_id, window)
        .await
    {
        tracing::warn!(error = %e, "revoking a consent failed");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "revoke failed" })),
        )
            .into_response();
    }
    Json(json!({ "ok": true })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_next_accepts_only_this_hosts_authorize() {
        let issuer = "https://api.origa.jp";
        let app = "https://app.origa.jp";
        assert_eq!(
            bridge_next(issuer, app, Some("https://api.origa.jp/authorize?x=1")),
            "https://api.origa.jp/authorize?x=1"
        );
        assert_eq!(
            bridge_next(issuer, app, Some("/authorize?x=1")),
            "/authorize?x=1"
        );
        for bad in [
            "https://evil.example.org/authorize",
            "https://api.origa.jp.evil.example.org/authorize",
            "https://api.origa.jp/token",
            "//evil.example.org/authorize",
            "/consent",
            "javascript:alert(1)",
            "",
        ] {
            assert_eq!(
                bridge_next(issuer, app, Some(bad)),
                "https://app.origa.jp/connections",
                "{bad}"
            );
        }
        assert_eq!(
            bridge_next(issuer, app, None),
            "https://app.origa.jp/connections"
        );
    }
}
