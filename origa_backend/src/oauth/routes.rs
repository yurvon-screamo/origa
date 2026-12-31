//! OAuth host routes: the library service passthrough, the login pages and
//! callbacks, the consent submit and the connections page.

use super::pages::{Lang, connections_page, consent_page, login_page};
use super::sessions::{
    Decision, PENDING_COOKIE, SESSION_COOKIE, Sessions, approval_key, cookie, sanitize_next,
};
use crate::trailbase::TrailBaseError;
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

fn set_cookie(name: &str, value: &str) -> String {
    format!("{name}={value}; HttpOnly; Path=/; SameSite=Lax; Max-Age=86400")
}

/// Hands the request to the oauth-as service and converts its response.
async fn passthrough(
    State(app): State<crate::http::SharedState>,
    request: axum::http::Request<axum::body::Body>,
) -> Response {
    let state = app.oauth.clone();
    let (parts, body) = request.into_parts();
    let is_register = parts.uri.path() == "/register";
    if is_register {
        let mut hits = state.register_hits.lock().expect("register limiter lock");
        let now = std::time::Instant::now();
        hits.retain(|t| now.duration_since(*t) < std::time::Duration::from_secs(60));
        if hits.len() >= 30 {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        hits.push(now);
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

async fn login_submit(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    let next = sanitize_next(form.get("next").map(String::as_str));
    let email = form.get("email").cloned().unwrap_or_default();
    let password = form.get("password").cloned().unwrap_or_default();
    match state.trailbase.login_password(&email, &password).await {
        Ok(session) => {
            if let Err(e) = state.session_store.save(&session).await {
                tracing::warn!(error = %e, "storing the TrailBase session failed");
                return html(login_page(lang, &next, Some(lang_login_failed(lang))));
            }
            let sid = state.sessions.create(session.claims.sub.clone());
            let mut response = redirect(&next);
            response.headers_mut().insert(
                axum::http::header::SET_COOKIE,
                set_cookie(SESSION_COOKIE, &sid)
                    .parse()
                    .expect("cookie value is ours"),
            );
            response
        },
        Err(TrailBaseError::Status { status: 401, .. }) => {
            html(login_page(lang, &next, Some(lang_login_failed_401(lang))))
        },
        Err(e) => {
            tracing::warn!(error = %e, "TrailBase password login failed");
            html(login_page(lang, &next, Some(lang_login_failed(lang))))
        },
    }
}

fn lang_login_failed(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Sign-in is unavailable right now. Try again in a moment.",
        Lang::Ru => "Вход временно недоступен. Попробуйте через минуту.",
        Lang::Ko => "지금은 로그인할 수 없습니다. 잠시 후 다시 시도하세요.",
        Lang::Vi => "Đăng nhập hiện không khả dụng. Thử lại sau.",
        Lang::Ja => "現在ログインできません。しばらくしてからお試しください。",
    }
}

fn lang_login_failed_401(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Wrong email or password.",
        Lang::Ru => "Неверная почта или пароль.",
        Lang::Ko => "이메일 또는 비밀번호가 잘못되었습니다.",
        Lang::Vi => "Email hoặc mật khẩu sai.",
        Lang::Ja => "メールアドレスまたはパスワードが違います。",
    }
}

async fn provider_start(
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
    let _ = headers;
    let mut response = redirect(&url);
    response.headers_mut().insert(
        axum::http::header::SET_COOKIE,
        set_cookie(PENDING_COOKIE, &pending)
            .parse()
            .expect("cookie value is ours"),
    );
    response
}

async fn trailbase_callback(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    let Some(code) = query.get("code").cloned() else {
        return html(login_page(
            lang,
            "/oauth/connections",
            Some("Provider returned no code"),
        ));
    };
    let Some(pending_id) = cookie(&headers, PENDING_COOKIE) else {
        return html(login_page(
            lang,
            "/oauth/connections",
            Some("Login session expired, start again"),
        ));
    };
    let Some(pending) = state.sessions.take_pending(&pending_id) else {
        return html(login_page(
            lang,
            "/oauth/connections",
            Some("Login session expired, start again"),
        ));
    };
    match state
        .trailbase
        .exchange_code(&code, &pending.verifier)
        .await
    {
        Ok(session) => {
            if let Err(e) = state.session_store.save(&session).await {
                tracing::warn!(error = %e, "storing the TrailBase session failed");
                return html(login_page(
                    lang,
                    &pending.next,
                    Some(lang_login_failed(lang)),
                ));
            }
            let sid = state.sessions.create(session.claims.sub.clone());
            let mut response = redirect(&pending.next);
            response.headers_mut().insert(
                axum::http::header::SET_COOKIE,
                set_cookie(SESSION_COOKIE, &sid)
                    .parse()
                    .expect("cookie value is ours"),
            );
            response
        },
        Err(e) => {
            tracing::warn!(error = %e, "TrailBase code exchange failed");
            html(login_page(
                lang,
                &pending.next,
                Some(lang_login_failed(lang)),
            ))
        },
    }
}

fn pkce_verifier() -> String {
    let mut bytes = [0u8; 32];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut bytes);
    base64url(&bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[n as usize & 63] as char);
        }
    }
    out
}

/// The consent decision: a one-shot approval recorded by the consent page
/// wins; a remembered consent that already covers the request approves;
/// anything else renders the consent page.
pub fn approval_decision(sessions: &Sessions, req: &ApprovalRequest<'_>) -> ApprovalDecision {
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
    let page = consent_page(
        lang,
        req.client_id.as_str(),
        &req.scope.to_string(),
        &req.uri.to_string(),
        &csrf,
    );
    ApprovalDecision::Respond(Box::new(
        http::Response::builder()
            .header(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(oauth_as::http::Body::from(page.into_bytes()))
            .expect("consent page response builds"),
    ))
}

async fn consent_submit(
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

async fn connections(State(app): State<crate::http::SharedState>, headers: HeaderMap) -> Response {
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
        rows.push(super::pages::ConnectionRow {
            client_name: name,
            scope: consent.scope.to_string(),
            consent_id: consent.consent_id.to_string(),
        });
    }
    html(connections_page(lang, &rows, &csrf, None))
}

async fn revoke_connection(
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
