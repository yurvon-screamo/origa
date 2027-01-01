//! Part of `routes.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Client IP for the rate limit: the first hop of X-Forwarded-For (Railway
/// sets it), else a shared bucket.
pub(crate) fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|ip| ip.trim().to_string())
        .filter(|ip| !ip.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}
pub(crate) fn convert(response: http::Response<oauth_as::http::Body>) -> Response {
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
/// The message key (landing canon `strings.json`) for a refused sign-up.
pub(crate) fn register_failed_key(error: &TrailBaseError) -> &'static str {
    match error {
        TrailBaseError::Status { status: 409, .. } => "register_exists",
        _ => "register_unavailable",
    }
}
pub(crate) async fn provider_start(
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
