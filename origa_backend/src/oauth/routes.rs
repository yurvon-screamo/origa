//! OAuth host routes: the library service passthrough, the cross-origin
//! session bridge, and the JSON consent / connections surface. The
//! browser UI (login, consent, connections screens) lives in the
//! application since task origa#3581; this host only redirects and
//! answers JSON.

use super::HostState;
use super::sessions::{
    Decision, SESSION_COOKIE, SESSION_MAX_AGE_SECS, Sessions, approval_key, cookie,
};
use crate::analytics::{Event, Outcome};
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
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// The legacy application origin (the TrailBase-hosted UI leg): its
/// builds carry the consent/connections screens too, so CORS answers it
/// next to the canonical application origin (review ux#3581 round 2).
const LEGACY_APP_ORIGIN: &str = "https://app.origa.uwuwu.net";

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

/// The analytics event of a passthrough path, if the path gets one
/// (discovery does not, task origa#3593).
fn passthrough_event(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/register" => Some(("mcp_oauth_register", "/register")),
        "/authorize" => Some(("mcp_oauth_authorize", "/authorize")),
        "/token" => Some(("mcp_oauth_token", "/token")),
        "/revoke" => Some(("mcp_oauth_revoke", "/revoke")),
        _ => None,
    }
}

/// Hands the request to the oauth-as service, converts its response and
/// emits the path's analytics event (task origa#3593). The response is
/// parsed once here (status, `Location`, JSON `error`/`client_id`) and
/// the same bytes build the answer.
async fn passthrough(
    State(app): State<crate::http::SharedState>,
    request: axum::http::Request<axum::body::Body>,
) -> Response {
    let state = app.oauth.clone();
    let started = std::time::Instant::now();
    let (parts, body) = request.into_parts();
    let path = parts.uri.path().to_string();
    let language = super::lang::Lang::from_headers(&parts.headers)
        .code()
        .to_string();
    let event_of = passthrough_event(&path);
    let query_client = parts
        .uri
        .query()
        .and_then(|query| form_field(query, "client_id"));
    // The library answers an anonymous /authorize with 403; the host sends
    // the browser to the application login first and returns it to the
    // same authorize URI afterwards (the bridge plants the session).
    if path == "/authorize" && session_subject(&state, &parts.headers).is_none() {
        if let Some((name, event_path)) = event_of {
            let mut event = Event::with_start(name, event_path, started);
            event.outcome = Outcome::Error;
            event.error_code = Some("login_required".to_string());
            event.client_id = query_client.clone();
            event.language = Some(language.clone());
            state.analytics.emit(&state, event).await;
        }
        let next = percent_encode(&format!("{}{}", state.issuer, parts.uri));
        return redirect(&format!("{}/login?next={next}", state.app_url));
    }
    if path == "/register" {
        let ip = client_ip(&parts.headers);
        if register_limited(&state, &ip) {
            if let Some((name, event_path)) = event_of {
                let mut event = Event::with_start(name, event_path, started);
                event.outcome = Outcome::Error;
                event.error_code = Some("rate_limited".to_string());
                event.language = Some(language.clone());
                state.analytics.emit(&state, event).await;
            }
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
    }
    // The consent screen names the client by its registered name. The
    // approval resolver of the library is synchronous, so the name is read
    // from the store here, on the request that will show the screen, and kept
    // for a few minutes in a bounded memo.
    let authorize_subject = if path == "/authorize" {
        cache_client_name(&state, &parts.uri).await;
        session_subject(&state, &parts.headers)
    } else {
        None
    };
    let bytes = axum::body::to_bytes(body, 1024 * 1024)
        .await
        .unwrap_or_default();
    // Only the two named fields leave a token/revoke body (see
    // `form_field`); the rest is handed to the service and dropped here.
    let form_text = String::from_utf8_lossy(&bytes).into_owned();
    let form_client = form_field(&form_text, "client_id");
    let grant_type = form_field(&form_text, "grant_type");
    let mut builder = http::Request::builder().method(parts.method).uri(parts.uri);
    for (name, value) in parts.headers.iter() {
        builder = builder.header(name, value);
    }
    let request = match builder.body(oauth_as::http::Body::from(bytes)) {
        Ok(request) => request,
        Err(_) => {
            if let Some((name, event_path)) = event_of {
                let mut event = Event::with_start(name, event_path, started);
                event.outcome = Outcome::Error;
                event.error_code = Some("http_400".to_string());
                event.language = Some(language.clone());
                state.analytics.emit(&state, event).await;
            }
            return StatusCode::BAD_REQUEST.into_response();
        },
    };
    let response = state.service.handle(request).await;
    let (response_parts, response_body) = response.into_parts();
    let status = response_parts.status;
    let response_headers: Vec<_> = response_parts
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let response_bytes = response_body.into_bytes();
    if let Some((name, event_path)) = event_of {
        emit_passthrough_event(
            &state,
            &path,
            name,
            event_path,
            started,
            &language,
            &authorize_subject,
            &query_client,
            &form_client,
            &grant_type,
            status,
            &response_headers,
            &response_bytes,
        )
        .await;
    }
    convert(status, &response_headers, response_bytes)
}

/// Builds and emits the passthrough step event from the parsed
/// response (status, `Location`, JSON `error`/`client_id`) - the
/// branchy part of `passthrough`, kept out of the handler body.
#[allow(clippy::too_many_arguments)]
async fn emit_passthrough_event(
    state: &Arc<HostState>,
    path: &str,
    name: &'static str,
    event_path: &'static str,
    started: std::time::Instant,
    language: &str,
    authorize_subject: &Option<String>,
    query_client: &Option<String>,
    form_client: &Option<String>,
    grant_type: &Option<String>,
    status: StatusCode,
    response_headers: &[(axum::http::HeaderName, axum::http::HeaderValue)],
    response_bytes: &[u8],
) {
    let document =
        serde_json::from_slice::<serde_json::Value>(response_bytes).unwrap_or(Value::Null);
    let json_error = document
        .get("error")
        .and_then(|value| value.as_str())
        .map(str::to_string);
    let location = response_headers
        .iter()
        .find(|(header, _)| *header == axum::http::header::LOCATION)
        .and_then(|(_, value)| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let mut event = Event::with_start(name, event_path, started);
    event.language = Some(language.to_string());
    event.subject = authorize_subject.clone();
    event.client_id = match path {
        "/register" => document
            .get("client_id")
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or(form_client.clone()),
        "/authorize" => query_client.clone(),
        _ => form_client.clone(),
    };
    if path == "/token" {
        event.data.grant_type = wire_grant_type(grant_type.clone());
    }
    if path == "/revoke" {
        event.data.kind = Some("token".to_string());
    }
    let login_redirect =
        path == "/authorize" && location.starts_with(&format!("{}/login", state.app_url));
    if login_redirect
        || json_error.is_some()
        || status.is_client_error()
        || status.is_server_error()
    {
        event.outcome = Outcome::Error;
        event.error_code = Some(if login_redirect {
            "login_required".to_string()
        } else {
            json_error.unwrap_or_else(|| format!("http_{}", status.as_u16()))
        });
    }
    state.analytics.emit(state, event).await;
}

fn convert(
    status: axum::http::StatusCode,
    headers: &[(axum::http::HeaderName, axum::http::HeaderValue)],
    body: axum::body::Bytes,
) -> Response {
    let mut builder = axum::response::Response::builder().status(status);
    for (name, value) in headers {
        builder = builder.header(name, value);
    }
    match builder.body(axum::body::Body::from(body)) {
        Ok(response) => response,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// How long a client name stays in the memo of the consent screen.
pub(crate) const CLIENT_NAME_TTL: Duration = Duration::from_secs(600);

/// Percent-decodes one urlencoded component (`+` is a space in form
/// bodies). Invalid sequences pass through unchanged.
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            },
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 3;
                    },
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    },
                }
            },
            byte => {
                out.push(byte);
                i += 1;
            },
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads one field of a urlencoded form body or query string. Only the
/// caller-named field is ever taken out of a body (task origa#3593):
/// token-endpoint events read `client_id` and `grant_type` this way and
/// the rest of the body is dropped unread.
fn form_field(encoded: &str, field: &str) -> Option<String> {
    encoded
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| percent_decode(key) == field)
        .map(|(_, value)| percent_decode(value))
        .filter(|value| !value.is_empty())
}

fn wire_decision(value: &str) -> Option<String> {
    matches!(value, "deny" | "once" | "remember").then(|| value.to_string())
}

/// The token endpoint answers unauthenticated callers, so its
/// `grant_type` is attacker text: only the two grant classes this
/// server issues reach the log and Umami by name, anything else is
/// the class `other` (task origa#3593, review C2).
fn wire_grant_type(value: Option<String>) -> Option<String> {
    match value.as_deref() {
        Some("authorization_code" | "refresh_token") => value,
        Some(_) => Some("other".to_string()),
        None => None,
    }
}

/// One minute-window registration hit recorded; `true` when the caller
/// is already at the bound. The guard never leaves this function, so
/// no `.await` ever holds it.
fn register_limited(state: &Arc<HostState>, ip: &str) -> bool {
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
    let window = hits.entry(ip.to_string()).or_default();
    if window.len() >= 30 {
        true
    } else {
        window.push(now);
        false
    }
}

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

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::to_string)
}

fn unauthorized() -> Response {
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
async fn validate_subject(state: &Arc<HostState>, headers: &HeaderMap) -> Result<String, Response> {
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
async fn bridge(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let started = std::time::Instant::now();
    let language = super::lang::Lang::from_headers(&headers).code().to_string();
    // Login CSRF guard: browsers always send Origin on a cross-origin
    // POST, and only the two web application origins may plant a
    // session in this browser. A missing Origin is a deliberate pass
    // for non-browser clients (tests, curl) — no browser form POST can
    // omit it, so the guard keeps its teeth where it matters.
    if let Some(origin) = headers
        .get(axum::http::header::ORIGIN)
        .and_then(|v| v.to_str().ok())
    {
        if origin != state.app_url && origin != LEGACY_APP_ORIGIN {
            let mut event =
                Event::with_start("mcp_oauth_session_bridge", "/oauth/session", started);
            event.outcome = Outcome::Error;
            event.error_code = Some("forbidden_origin".to_string());
            event.language = Some(language.clone());
            state.analytics.emit(&state, event).await;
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
        let mut event = Event::with_start("mcp_oauth_session_bridge", "/oauth/session", started);
        event.outcome = Outcome::Error;
        event.error_code = Some("token_refused".to_string());
        event.language = Some(language.clone());
        state.analytics.emit(&state, event).await;
        return redirect(&login_url);
    };
    let claims = match JwtClaims::decode(&auth_token) {
        Ok(claims) => claims,
        Err(_) => {
            let mut event =
                Event::with_start("mcp_oauth_session_bridge", "/oauth/session", started);
            event.outcome = Outcome::Error;
            event.error_code = Some("token_refused".to_string());
            event.language = Some(language.clone());
            state.analytics.emit(&state, event).await;
            return redirect(&login_url);
        },
    };
    if state
        .trailbase
        .records(&auth_token)
        .fetch(&claims.sub)
        .await
        .is_err()
    {
        tracing::warn!("bridge access token validation refused");
        let mut event = Event::with_start("mcp_oauth_session_bridge", "/oauth/session", started);
        event.outcome = Outcome::Error;
        event.error_code = Some("token_refused".to_string());
        event.language = Some(language.clone());
        state.analytics.emit(&state, event).await;
        return redirect(&login_url);
    }
    // The supplied pair is validated and dropped: storing the
    // application's refresh token would make this backend a second
    // owner of a rotating chain (review high, round 2). The backend's
    // learning tools act through its own service session instead.
    let sid = state.sessions.create(claims.sub.clone());
    let mut event = Event::with_start("mcp_oauth_session_bridge", "/oauth/session", started);
    event.subject = Some(claims.sub.clone());
    event.language = Some(language.clone());
    state.analytics.emit(&state, event).await;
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
}

async fn consent_submit(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Json(body): Json<ConsentBody>,
) -> Response {
    let state = app.oauth.clone();
    let started = std::time::Instant::now();
    let language = super::lang::Lang::from_headers(&headers).code().to_string();
    let subject = match validate_subject(&state, &headers).await {
        Ok(subject) => subject,
        Err(response) => {
            let mut event = Event::with_start("mcp_oauth_consent", "/oauth/consent", started);
            event.outcome = Outcome::Error;
            event.error_code = Some("unauthorized".to_string());
            event.client_id = Some(body.client_id.clone());
            event.data.decision = wire_decision(&body.decision);
            event.language = Some(language);
            state.analytics.emit(&state, event).await;
            return response;
        },
    };
    // The approval is read back under the cookie session's subject at
    // /authorize. A different signed-in account (the app session changed
    // while this host's longer-lived cookie did not) would loop
    // authorize -> consent forever, so the mismatch is refused here.
    if let Some(cookie_subject) = session_subject(&state, &headers) {
        if cookie_subject != subject {
            let mut event = Event::with_start("mcp_oauth_consent", "/oauth/consent", started);
            event.outcome = Outcome::Error;
            event.error_code = Some("subject_mismatch".to_string());
            event.subject = Some(subject.clone());
            event.client_id = Some(body.client_id.clone());
            event.data.decision = wire_decision(&body.decision);
            event.language = Some(language);
            state.analytics.emit(&state, event).await;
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
            let mut event = Event::with_start("mcp_oauth_consent", "/oauth/consent", started);
            event.outcome = Outcome::Error;
            event.error_code = Some("invalid_decision".to_string());
            event.subject = Some(subject.clone());
            event.client_id = Some(body.client_id.clone());
            event.language = Some(language);
            state.analytics.emit(&state, event).await;
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "invalid decision" })),
            )
                .into_response();
        },
    };
    let key = approval_key(&body.client_id, &body.scope);
    state.sessions.record_approval(&subject, key, decision);
    let mut event = Event::with_start("mcp_oauth_consent", "/oauth/consent", started);
    event.subject = Some(subject);
    event.client_id = Some(body.client_id.clone());
    event.data.decision = Some(body.decision.clone());
    event.language = Some(language);
    state.analytics.emit(&state, event).await;
    Json(json!({ "ok": true })).into_response()
}

async fn connections(State(app): State<crate::http::SharedState>, headers: HeaderMap) -> Response {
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
struct RevokeBody {
    consent_id: String,
}

async fn revoke_connection(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Json(body): Json<RevokeBody>,
) -> Response {
    let state = app.oauth.clone();
    let started = std::time::Instant::now();
    let language = super::lang::Lang::from_headers(&headers).code().to_string();
    let subject = match validate_subject(&state, &headers).await {
        Ok(subject) => subject,
        Err(response) => {
            let mut event =
                Event::with_start("mcp_oauth_revoke", "/oauth/connections/revoke", started);
            event.outcome = Outcome::Error;
            event.error_code = Some("unauthorized".to_string());
            event.data.kind = Some("connection".to_string());
            event.language = Some(language);
            state.analytics.emit(&state, event).await;
            return response;
        },
    };
    // Ownership: a consent id from somebody else's list is not revoked.
    let found_client = match state.server.store().consents_for_subject(&subject).await {
        Ok(consents) => consents
            .iter()
            .find(|c| *c.consent_id.as_ref() == body.consent_id)
            .map(|c| c.client_id.as_str().to_string()),
        Err(e) => {
            tracing::warn!(error = %e, "checking consent ownership failed");
            let mut event =
                Event::with_start("mcp_oauth_revoke", "/oauth/connections/revoke", started);
            event.outcome = Outcome::Error;
            event.error_code = Some("revoke_failed".to_string());
            event.subject = Some(subject.clone());
            event.data.kind = Some("connection".to_string());
            event.language = Some(language);
            state.analytics.emit(&state, event).await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "revoke failed" })),
            )
                .into_response();
        },
    };
    let Some(found_client) = found_client else {
        let mut event = Event::with_start("mcp_oauth_revoke", "/oauth/connections/revoke", started);
        event.outcome = Outcome::Error;
        event.error_code = Some("not_found".to_string());
        event.subject = Some(subject.clone());
        event.data.kind = Some("connection".to_string());
        event.language = Some(language);
        state.analytics.emit(&state, event).await;
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response();
    };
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
        let mut event = Event::with_start("mcp_oauth_revoke", "/oauth/connections/revoke", started);
        event.outcome = Outcome::Error;
        event.error_code = Some("revoke_failed".to_string());
        event.subject = Some(subject);
        event.client_id = Some(found_client);
        event.data.kind = Some("connection".to_string());
        event.language = Some(language);
        state.analytics.emit(&state, event).await;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "revoke failed" })),
        )
            .into_response();
    }
    let mut event = Event::with_start("mcp_oauth_revoke", "/oauth/connections/revoke", started);
    event.subject = Some(subject);
    event.client_id = Some(found_client);
    event.data.kind = Some("connection".to_string());
    event.language = Some(language);
    state.analytics.emit(&state, event).await;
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
