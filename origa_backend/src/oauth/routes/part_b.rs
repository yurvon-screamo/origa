//! Part of `routes.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
/// Reads the name of the client an `/authorize` request names from the
/// store and remembers it for [`CLIENT_NAME_TTL`]; entries past the TTL are
/// dropped, so the memo follows the clients actually consenting.
pub(crate) async fn cache_client_name(state: &Arc<HostState>, uri: &axum::http::Uri) {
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
    use oauth_as::Storage;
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
pub(crate) async fn consent_submit(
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
pub(crate) async fn revoke_connection(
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
