//! Library-service passthrough: the protected-resource metadata and
//! the any-method proxy to the oauth-as library service.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use oauth_as::Storage;

use super::super::HostState;
use super::{CLIENT_NAME_TTL, client_ip, percent_encode, redirect, session_subject};

/// Protected-resource metadata (RFC 9728): the MCP resource and its
/// authorization server. Root and the /mcp suffix serve one document.
pub(super) async fn protected_resource(State(app): State<crate::http::SharedState>) -> Response {
    let mut doc = oauth_as::resource_metadata::ProtectedResourceConfig::new(
        app.oauth.issuer.clone() + "/mcp",
        app.oauth.issuer.clone(),
    );
    doc.scopes_supported = Some(
        super::super::SCOPES
            .iter()
            .map(|scope| scope.to_string())
            .collect(),
    );
    Json(oauth_as::resource_metadata::ProtectedResourceMetadata::from_config(&doc)).into_response()
}

/// Reads the name of the client an `/authorize` request names from the
/// store and remembers it for [`CLIENT_NAME_TTL`]; entries past the TTL are
/// dropped, so the memo follows the clients actually consenting.
pub(super) async fn cache_client_name(state: &Arc<HostState>, uri: &axum::http::Uri) {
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

/// Hands the request to the oauth-as service and converts its response.
pub(super) async fn passthrough(
    State(app): State<crate::http::SharedState>,
    request: axum::http::Request<axum::body::Body>,
) -> Response {
    let state = app.oauth.clone();
    let (parts, body) = request.into_parts();
    // The library answers an anonymous /authorize with 403; the host sends
    // the browser to its login page first and returns it to the same URI.
    let path = parts.uri.path().to_string();
    if path == "/authorize" && session_subject(&state, &parts.headers).is_none() {
        let next = percent_encode(&parts.uri.to_string());
        return redirect(&format!("/oauth/login?next={next}"));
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
            window.retain(|t| now.duration_since(*t) < std::time::Duration::from_secs(60));
            !window.is_empty()
        });
        let window = hits.entry(ip).or_default();
        if window.len() >= 30 {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        window.push(now);
    }
    // The consent page names the client by its registered name. The
    // approval resolver of the library is synchronous, so the name is read
    // from the store here, on the request that will show the page, and kept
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

pub(super) fn convert(response: http::Response<oauth_as::http::Body>) -> Response {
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
