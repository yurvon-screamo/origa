//! The MCP backend (`api.origa.jp`) as seen from the application UI:
//! the cross-origin login bridge, the consent answer and the
//! connections list (task origa#3581). The backend renders no UI of its
//! own; login, consent and connections all happen here, in this design
//! system. The backend calls authenticate with the signed-in UI
//! session's access token (validated at TrailBase by a records read;
//! the refresh token is never spent by these calls).

use serde::{Deserialize, Serialize};
#[cfg(target_arch = "wasm32")]
use serde_json::Value;

use crate::repository::session::TrailBaseSession;

/// localStorage key of the stashed external `next` (web builds only —
/// the bridge is a browser navigation concern).
#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(dead_code, reason = "stash storage is web-only")
)]
pub const EXTERNAL_NEXT_KEY: &str = "origa_external_next";
/// A stashed `next` older than this is dropped, never followed.
#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(dead_code, reason = "stash storage is web-only")
)]
pub const EXTERNAL_NEXT_TTL_MS: i64 = 30 * 60 * 1000;

/// A validated external return target carried across the login page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExternalNext {
    /// Absolute authorize URL on the backend origin: after login the
    /// bridge form POST on the backend plants the session and the
    /// browser lands back on `/authorize`.
    BridgeToAuthorize(String),
    /// Relative path on this origin (`/consent…` or `/connections…`):
    /// after login the SPA navigates there directly.
    Relative(String),
}

/// Parses one `next` query value. Valid shapes only: an absolute URL
/// whose origin is exactly the backend API origin and whose path is
/// `/authorize`, or a relative `/consent` / `/connections` path of this
/// origin. Everything else (foreign origins, lookalike hosts, other
/// paths, scheme tricks) is ignored — the login behaves as if no
/// `next` was given.
pub fn parse_external_next(value: &str, api_base: &str) -> Option<ExternalNext> {
    let api_base = api_base.trim_end_matches('/');
    if let Some(rest) = value.strip_prefix(api_base) {
        let path = rest.split(['?', '#']).next().unwrap_or(rest);
        if path == "/authorize" {
            return Some(ExternalNext::BridgeToAuthorize(value.to_string()));
        }
        return None;
    }
    if value.starts_with('/') && !value.starts_with("//") && !value.contains('\\') {
        let path = value.split(['?', '#']).next().unwrap_or(value);
        if path == "/consent" || path == "/connections" {
            return Some(ExternalNext::Relative(value.to_string()));
        }
    }
    None
}

/// Whether a relative `return_to` is a same-origin authorize path the
/// consent screen may navigate the browser to on the backend host.
pub fn is_authorize_return_to(value: &str) -> bool {
    value.starts_with("/authorize")
        && !value.starts_with("//")
        && !value.contains('\\')
        && matches!(value[10..].chars().next(), None | Some('?') | Some('#'))
}

/// What the App-level Effect does when authentication flips (task
/// origa#3581, plan review finding 6: the relative case needs its own
/// outcome — `NavigateHome` always goes to `/home`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RedirectDecision {
    /// Run the backend bridge with this authorize URL (the Effect does
    /// not navigate; the form POST navigates the browser).
    Bridge(String),
    /// Navigate inside the SPA to this relative path (`/consent…` or
    /// `/connections…`).
    NavigateTo(String),
    /// The ordinary post-login landing (`/home`).
    NavigateHome,
    /// Nothing: not authenticated, or not on the login page.
    Nothing,
}

/// Pure decision of the App Effect. The stash is the raw stashed `next`
/// (already TTL-checked by the caller); `api_base` validates it again.
pub fn login_redirect_decision(
    pathname: &str,
    authenticated: bool,
    stash: Option<&str>,
    api_base: &str,
) -> RedirectDecision {
    if !authenticated || pathname != "/login" {
        return RedirectDecision::Nothing;
    }
    match stash.and_then(|raw| parse_external_next(raw, api_base)) {
        Some(ExternalNext::BridgeToAuthorize(raw)) => RedirectDecision::Bridge(raw),
        Some(ExternalNext::Relative(raw)) => RedirectDecision::NavigateTo(raw),
        None => RedirectDecision::NavigateHome,
    }
}

#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(dead_code, reason = "stash storage is web-only")
)]
#[derive(Clone, Serialize, Deserialize)]
struct StashedNext {
    next: String,
    saved_at_ms: i64,
}

/// Epoch milliseconds. The stash must survive full page loads (the
/// provider login returns on a fresh document), so the wall clock —
/// not `performance.now()` — timestamps it.
pub fn now_epoch_ms() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now() as i64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

/// Writes the stash (web builds). A newer valid `next` overwrites the
/// older one.
pub fn stash_external_next(raw: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use gloo_storage::Storage as _;
        let payload = StashedNext {
            next: raw.to_string(),
            saved_at_ms: now_epoch_ms(),
        };
        if let Ok(json) = serde_json::to_string(&payload) {
            let _ = gloo_storage::LocalStorage::set(EXTERNAL_NEXT_KEY, json);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = raw;
    }
}

/// Reads the stash without consuming it; an expired or malformed entry
/// is deleted and reads as absent.
pub fn peek_external_next() -> Option<String> {
    let now_ms = now_epoch_ms();
    #[cfg(target_arch = "wasm32")]
    {
        use gloo_storage::Storage as _;
        let json: String = gloo_storage::LocalStorage::get(EXTERNAL_NEXT_KEY).ok()?;
        let parsed: StashedNext = serde_json::from_str(&json).ok()?;
        if now_ms.saturating_sub(parsed.saved_at_ms) > EXTERNAL_NEXT_TTL_MS
            || parsed.saved_at_ms > now_ms
        {
            clear_external_next();
            return None;
        }
        Some(parsed.next)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = now_ms;
        None
    }
}

/// Takes (reads and deletes) the stash.
pub fn take_external_next() -> Option<String> {
    let value = peek_external_next();
    if value.is_some() {
        clear_external_next();
    }
    value
}

/// Clears the stash (logout, or after the bridge consumed it).
pub fn clear_external_next() {
    #[cfg(target_arch = "wasm32")]
    {
        use gloo_storage::Storage as _;
        gloo_storage::LocalStorage::delete(EXTERNAL_NEXT_KEY);
    }
}

/// Restores a taken stash after a failed bridge preflight, keeping the
/// original timestamp semantics simple: the retry window restarts.
pub fn restore_external_next(raw: &str) {
    stash_external_next(raw);
}

/// Percent-encodes one query value (RFC 3986 unreserved kept), the
/// mirror of `query_param`'s decoder.
pub fn percent_encode_component(value: &str) -> String {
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

/// One query parameter of a `location.search` string, percent-decoded
/// (the backend percent-encodes the absolute authorize `next`).
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(
        dead_code,
        reason = "only the web login/consent screens read the query"
    )
)]
pub fn query_param(search: &str, name: &str) -> Option<String> {
    let query = search.strip_prefix('?').unwrap_or(search);
    for pair in query.split('&') {
        if let Some(value) = pair.strip_prefix(&format!("{name}=")) {
            return Some(percent_decode(value));
        }
    }
    None
}

#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(
        dead_code,
        reason = "only the web login/consent screens read the query"
    )
)]
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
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
            b'+' => {
                out.push(b' ');
                i += 1;
            },
            byte => {
                out.push(byte);
                i += 1;
            },
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Runs the bridge once: session from the UI store, discovery preflight,
/// then the top-level form POST. On any preflight failure the stash is
/// restored and `bridge_failed` lights the login-page retry.
pub fn run_bridge(bridge_failed: leptos::prelude::RwSignal<bool>, next_raw: String) {
    use leptos::prelude::Set as _;
    leptos::task::spawn_local(async move {
        let Some(session) = crate::repository::get_session_async().await else {
            restore_external_next(&next_raw);
            bridge_failed.set(true);
            return;
        };
        if !backend_reachable().await {
            tracing::warn!("backend bridge preflight: discovery unreachable");
            restore_external_next(&next_raw);
            bridge_failed.set(true);
            return;
        }
        bridge_failed.set(false);
        if !bridge_form_submit(&session, &next_raw) {
            restore_external_next(&next_raw);
            bridge_failed.set(true);
        }
    });
}

/// One JSON call to the backend. Errors carry a short stable reason
/// (transport vs status) — never token material.
#[cfg(target_arch = "wasm32")]
async fn backend_json(
    method: &str,
    path: &str,
    session: Option<&TrailBaseSession>,
    body: Option<Value>,
) -> Result<Value, String> {
    use crate::utils::net_timeout::{AUTH_IDLE_TIMEOUT_MS, send_request_idle};
    use wasm_bindgen::JsValue;

    let url = format!("{}{}", crate::core::config::backend_api_url(), path);
    let init = web_sys::RequestInit::new();
    init.set_method(method);
    let headers = js_sys::Array::new();
    let push = |name: &str, value: &str| {
        let pair = js_sys::Array::new();
        pair.push(&JsValue::from_str(name));
        pair.push(&JsValue::from_str(value));
        headers.push(&pair);
    };
    if let Some(session) = session {
        // Bearer access token only: TrailBase rotates the refresh token
        // on every use, and the application's own single-flight refresh
        // owns it — the backend must never spend it (review ux#3581).
        push("authorization", &format!("Bearer {}", session.auth_token));
    }
    if body.is_some() {
        push("content-type", "application/json");
    }
    init.set_headers(&headers.into());
    if let Some(body) = &body {
        let text = serde_json::to_string(body).map_err(|e| format!("serialize: {e}"))?;
        init.set_body(&JsValue::from_str(&text));
    }
    let sent = send_request_idle(&url, &init, AUTH_IDLE_TIMEOUT_MS)
        .await
        .map_err(|e| format!("transport: {e}"))?;
    let status = sent.response.status();
    let text = String::from_utf8_lossy(&sent.bytes).into_owned();
    if !(200..300).contains(&status) {
        return Err(format!("status {status}"));
    }
    serde_json::from_str(&text).map_err(|e| format!("decode: {e}"))
}

/// Whether the backend discovery document answers (the bridge
/// preflight: a plain GET with no credentials).
pub async fn backend_reachable() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        backend_json("GET", "/.well-known/oauth-authorization-server", None, None)
            .await
            .is_ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

/// Answers the consent prompt on the backend: one JSON call. `decision`
/// is `deny`, `once` or `remember`.
pub async fn submit_consent(
    decision: &str,
    client_id: &str,
    scope: &str,
    session: &TrailBaseSession,
) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        backend_json(
            "POST",
            "/oauth/consent",
            Some(session),
            Some(serde_json::json!({
                "client_id": client_id,
                "scope": scope,
                "decision": decision,
            })),
        )
        .await
        .map(|_| ())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (decision, client_id, scope, session);
        Err("backend calls are web-only".to_string())
    }
}

/// One connection row of the backend JSON list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendConnection {
    pub client_id: String,
    pub client_name: String,
    pub scope: String,
    pub consent_id: String,
    pub granted_at: String,
}

/// Lists the caller's granted connections from the backend JSON.
pub async fn list_connections(
    session: &TrailBaseSession,
) -> Result<Vec<BackendConnection>, String> {
    #[cfg(target_arch = "wasm32")]
    {
        let value = backend_json("GET", "/oauth/connections", Some(session), None).await?;
        let rows = value
            .get("connections")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(rows
            .iter()
            .map(|row| BackendConnection {
                client_id: row["client_id"].as_str().unwrap_or_default().to_string(),
                client_name: row["client_name"].as_str().unwrap_or_default().to_string(),
                scope: row["scope"].as_str().unwrap_or_default().to_string(),
                consent_id: row["consent_id"].as_str().unwrap_or_default().to_string(),
                granted_at: row["granted_at"].as_str().unwrap_or_default().to_string(),
            })
            .collect())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = session;
        Err("backend calls are web-only".to_string())
    }
}

/// Revokes one connection on the backend.
pub async fn revoke_connection(consent_id: &str, session: &TrailBaseSession) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        backend_json(
            "POST",
            "/oauth/connections/revoke",
            Some(session),
            Some(serde_json::json!({ "consent_id": consent_id })),
        )
        .await
        .map(|_| ())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (consent_id, session);
        Err("backend calls are web-only".to_string())
    }
}

/// Submits the bridge form: a top-level POST to `{api}/oauth/session`
/// with the token pair in the form body (first-party cookie context —
/// the reason this is a form and not a credentialed fetch). Returns
/// false when the DOM could not be built; the caller then keeps the
/// stash and shows the retry affordance.
pub fn bridge_form_submit(session: &TrailBaseSession, next: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return false;
        };
        let Ok(form) = document.create_element("form") else {
            return false;
        };
        let action = format!("{}/oauth/session", crate::core::config::backend_api_url());
        let _ = form.set_attribute("method", "post");
        let _ = form.set_attribute("action", &action);
        let _ = form.set_attribute("style", "display:none");
        // No refresh_token field: the backend validates the access
        // token and drops the pair (its MCP work runs on its own
        // service session — one rotating chain, one owner).
        for (name, value) in [("auth_token", session.auth_token.as_str()), ("next", next)] {
            let Ok(input) = document.create_element("input") else {
                return false;
            };
            let _ = input.set_attribute("type", "hidden");
            let _ = input.set_attribute("name", name);
            let _ = input.set_attribute("value", value);
            form.append_child(&input).ok();
        }
        let Some(body) = document.body() else {
            return false;
        };
        if body.append_child(&form).is_err() {
            return false;
        }
        let Ok(html_form) = form.dyn_into::<web_sys::HtmlFormElement>() else {
            return false;
        };
        html_form.submit().is_ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (session, next);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const API: &str = "https://api.origa.jp";

    #[test]
    fn parses_only_the_backend_authorize_and_relative_screens() {
        assert_eq!(
            parse_external_next("https://api.origa.jp/authorize?x=1", API),
            Some(ExternalNext::BridgeToAuthorize(
                "https://api.origa.jp/authorize?x=1".to_string()
            ))
        );
        assert_eq!(
            parse_external_next("/consent?client_id=c", API),
            Some(ExternalNext::Relative("/consent?client_id=c".to_string()))
        );
        assert_eq!(
            parse_external_next("/connections", API),
            Some(ExternalNext::Relative("/connections".to_string()))
        );
        for bad in [
            "https://evil.example.org/authorize",
            "https://api.origa.jp.evil.example.org/authorize",
            "https://api.origa.jp/token",
            "https://api.origa.jp/authorizeextra",
            "//evil.example.org/authorize",
            "/words",
            "/consentextra",
            "javascript:alert(1)",
            "",
        ] {
            assert_eq!(parse_external_next(bad, API), None, "{bad}");
        }
    }

    #[test]
    fn trailing_slash_of_the_api_base_does_not_break_the_origin_check() {
        assert!(
            parse_external_next("https://api.origa.jp/authorize", "https://api.origa.jp/")
                .is_some()
        );
    }

    #[test]
    fn authorize_return_to_is_exactly_the_authorize_path() {
        assert!(is_authorize_return_to("/authorize"));
        assert!(is_authorize_return_to("/authorize?response_type=code"));
        assert!(!is_authorize_return_to("/authorizeextra"));
        assert!(!is_authorize_return_to("//evil.example.org/authorize"));
        assert!(!is_authorize_return_to("/consent"));
    }

    #[test]
    fn query_param_decodes_the_backend_next() {
        let search = "?next=https%3A%2F%2Fapi.origa.jp%2Fauthorize%3Fscope%3Dread%2Breview&x=1";
        assert_eq!(
            query_param(search, "next").as_deref(),
            Some("https://api.origa.jp/authorize?scope=read+review")
        );
        assert_eq!(query_param(search, "missing"), None);
        assert_eq!(query_param("", "next"), None);
    }

    #[test]
    fn decision_routes_the_relative_case_to_its_screen() {
        // Plan review finding 6: login via /login?next=/connections
        // lands on /connections, not /home.
        assert_eq!(
            login_redirect_decision("/login", true, Some("/connections"), API),
            RedirectDecision::NavigateTo("/connections".to_string())
        );
        assert_eq!(
            login_redirect_decision(
                "/login",
                true,
                Some("https://api.origa.jp/authorize?x=1"),
                API
            ),
            RedirectDecision::Bridge("https://api.origa.jp/authorize?x=1".to_string())
        );
        assert_eq!(
            login_redirect_decision("/login", true, None, API),
            RedirectDecision::NavigateHome
        );
        assert_eq!(
            login_redirect_decision("/login", false, Some("/connections"), API),
            RedirectDecision::Nothing
        );
        assert_eq!(
            login_redirect_decision("/words", true, Some("/connections"), API),
            RedirectDecision::Nothing
        );
        assert_eq!(
            login_redirect_decision("/login", true, Some("https://evil.example.org/x"), API),
            RedirectDecision::NavigateHome
        );
    }
}
