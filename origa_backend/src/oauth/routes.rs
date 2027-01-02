//! OAuth host routes: the library service passthrough, the cross-origin
//! session bridge, and the JSON consent / connections surface. The
//! browser UI (login, consent, connections screens) lives in the
//! application since task origa#3581; this host only redirects and
//! answers JSON.

use super::HostState;
use super::sessions::{
    Decision, SESSION_COOKIE, SESSION_MAX_AGE_SECS, Sessions, approval_key, cookie,
};
use crate::trailbase::jwt::JwtClaims;
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use oauth_as::http::ApprovalDecision;
use oauth_as::{ApprovalRequest, Storage};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Header carrying the TrailBase refresh token on the JSON calls whose
/// bearer is the access token (consent validation refreshes the pair).
const REFRESH_HEADER: &str = "x-refresh-token";

pub fn router(app_origin: &str) -> Router<crate::http::SharedState> {
    use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
    use tower_http::cors::{AllowOrigin, CorsLayer};
    let origin = HeaderValue::from_str(app_origin)
        .unwrap_or_else(|_| HeaderValue::from_static("https://app.origa.jp"));
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::exact(origin))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([
            AUTHORIZATION,
            CONTENT_TYPE,
            axum::http::HeaderName::from_static(REFRESH_HEADER),
        ])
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

fn set_cookie(issuer: &str, name: &str, value: &str) -> String {
    let secure = if issuer.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{name}={value}; HttpOnly; Path=/; SameSite=Lax; Max-Age={SESSION_MAX_AGE_SECS}{secure}"
    )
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

/// Client IP for the rate limit: the first hop of X-Forwarded-For (Railway
/// sets it), else a shared bucket.
fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|ip| ip.trim().to_string())
        .filter(|ip| !ip.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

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

/// The only `next` targets the bridge accepts: this host's `/authorize`
/// (absolute on the issuer origin, or relative). Everything else falls
/// back to the application's connections screen. Tokens never travel in
/// the URL: they arrive in the form body.
fn path_of(value: &str) -> &str {
    value.split(['?', '#']).next().unwrap_or(value)
}

fn bridge_next(issuer: &str, app_url: &str, next: Option<&str>) -> String {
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

/// Hands the request to the oauth-as service and converts its response.
async fn passthrough(
    State(app): State<crate::http::SharedState>,
    request: axum::http::Request<axum::body::Body>,
) -> Response {
    let state = app.oauth.clone();
    let (parts, body) = request.into_parts();
    // The library answers an anonymous /authorize with 403; the host sends
    // the browser to the application login first and returns it to the
    // same authorize URI afterwards (the bridge plants the session).
    let path = parts.uri.path().to_string();
    if path == "/authorize" && session_subject(&state, &parts.headers).is_none() {
        let next = percent_encode(&format!("{}{}", state.issuer, parts.uri));
        return redirect(&format!("{}/login?next={next}", state.app_url));
    }
    if path == "/register" {
        let ip = client_ip(&parts.headers);
        let mut hits = state
            .register_hits
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let now = std::time::Instant::now();
        // Entries older than a minute go, together with their empty keys.
        hits.retain(|_, window| {
            window.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
            !window.is_empty()
        });
        let window = hits.entry(ip).or_default();
        if window.len() >= 30 {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        window.push(now);
    }
    // The consent screen names the client by its registered name. The
    // approval resolver of the library is synchronous, so the name is read
    // from the store here, on the request that will show the screen, and kept
    // for a few minutes in a bounded memo.
    if path == "/authorize" {
        cache_client_name(&state, &parts.uri).await;
    }
    let bytes = axum::body::to_bytes(body, 1024 * 1024)
        .await
        .unwrap_or_default();
    let mut builder = http::Request::builder().method(parts.method).uri(parts.uri);
    for (name, value) in parts.headers.iter() {
        builder = builder.header(name, value);
    }
    let request = match builder.body(oauth_as::http::Body::from(bytes)) {
        Ok(request) => request,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let response = state.service.handle(request).await;
    convert(response)
}

fn convert(response: http::Response<oauth_as::http::Body>) -> Response {
    let (parts, body) = response.into_parts();
    let mut builder = axum::response::Response::builder().status(parts.status);
    for (name, value) in parts.headers.iter() {
        builder = builder.header(name, value);
    }
    match builder.body(axum::body::Body::from(body.into_bytes())) {
        Ok(response) => response,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// How long a client name stays in the memo of the consent screen.
const CLIENT_NAME_TTL: Duration = Duration::from_secs(600);

/// Reads the name of the client an `/authorize` request names from the
/// store and remembers it for [`CLIENT_NAME_TTL`]; entries past the TTL are
/// dropped, so the memo follows the clients actually consenting.
async fn cache_client_name(state: &Arc<HostState>, uri: &axum::http::Uri) {
    let Some(query) = uri.query() else {
        return;
    };
    let Some(client_id) = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "client_id")
        .map(|(_, value)| value.to_string())
    else {
        return;
    };
    let name = match state
        .server
        .store()
        .get_client(&oauth_as::ClientId::new(client_id.clone()))
        .await
    {
        Ok(Some(client)) => client
            .name
            .as_ref()
            .cloned()
            .unwrap_or_else(|| client_id.clone()),
        _ => return,
    };
    let mut memo = state.client_names.lock().unwrap_or_else(|e| e.into_inner());
    memo.retain(|_, (at, _)| at.elapsed() < CLIENT_NAME_TTL);
    memo.insert(client_id, (std::time::Instant::now(), name));
}

fn bearer_subject(headers: &HeaderMap) -> Option<String> {
    let token = headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    JwtClaims::decode(token).ok().map(|claims| claims.sub)
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "unauthorized" })),
    )
        .into_response()
}

/// Validates the caller's TrailBase pair by refreshing it at TrailBase
/// (C0c): the subject is the `sub` of the pair TrailBase just issued on
/// this connection, never of a caller-supplied token. A bearer access
/// token, when sent, must name the same subject. The refreshed pair is
/// stored, so the stored session follows any TrailBase-side rotation.
async fn validate_subject(
    state: &Arc<HostState>,
    headers: &HeaderMap,
    refresh_token: &str,
) -> Result<String, Response> {
    if refresh_token.trim().is_empty() {
        return Err(unauthorized());
    }
    let session = match state.trailbase.refresh(refresh_token).await {
        Ok(session) => session,
        Err(e) => {
            tracing::warn!(error = %e, "token validation refresh refused");
            return Err(unauthorized());
        },
    };
    if let Some(bearer_sub) = bearer_subject(headers) {
        if bearer_sub != session.claims.sub {
            return Err(unauthorized());
        }
    }
    if let Err(e) = state.session_store.save(&session).await {
        tracing::warn!(error = %e, "storing the refreshed TrailBase session failed");
    }
    Ok(session.claims.sub)
}

/// The cross-origin session bridge: a top-level form POST from the
/// application login carrying the TrailBase token pair. The response
/// plants this host's first-party session cookie and navigates to the
/// validated `next`.
async fn bridge(
    State(app): State<crate::http::SharedState>,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let login_url = format!("{}/login", state.app_url);
    let next = bridge_next(
        &state.issuer,
        &state.app_url,
        form.get("next").map(String::as_str),
    );
    let refresh_token = form.get("refresh_token").cloned().unwrap_or_default();
    if refresh_token.trim().is_empty() {
        return redirect(&login_url);
    }
    let session = match state.trailbase.refresh(&refresh_token).await {
        Ok(session) => session,
        Err(e) => {
            tracing::warn!(error = %e, "bridge token validation refused");
            return redirect(&login_url);
        },
    };
    if let Some(auth_token) = form.get("auth_token") {
        if let Ok(claims) = JwtClaims::decode(auth_token) {
            if claims.sub != session.claims.sub {
                return redirect(&login_url);
            }
        }
    }
    if let Err(e) = state.session_store.save(&session).await {
        tracing::warn!(error = %e, "storing the TrailBase session failed");
        return redirect(&login_url);
    }
    let sid = state.sessions.create(session.claims.sub.clone());
    let mut response = redirect(&next);
    response.headers_mut().insert(
        axum::http::header::SET_COOKIE,
        cookie_header(&state.issuer, SESSION_COOKIE, &sid),
    );
    response
}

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
struct ConsentBody {
    client_id: String,
    scope: String,
    decision: String,
    refresh_token: String,
}

async fn consent_submit(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Json(body): Json<ConsentBody>,
) -> Response {
    let state = app.oauth.clone();
    let subject = match validate_subject(&state, &headers, &body.refresh_token).await {
        Ok(subject) => subject,
        Err(response) => return response,
    };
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

fn refresh_token_of(headers: &HeaderMap) -> String {
    headers
        .get(REFRESH_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

async fn connections(State(app): State<crate::http::SharedState>, headers: HeaderMap) -> Response {
    let state = app.oauth.clone();
    let subject = match validate_subject(&state, &headers, &refresh_token_of(&headers)).await {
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
struct RevokeBody {
    consent_id: String,
    refresh_token: String,
}

async fn revoke_connection(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Json(body): Json<RevokeBody>,
) -> Response {
    let state = app.oauth.clone();
    if let Err(response) = validate_subject(&state, &headers, &body.refresh_token).await {
        return response;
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
