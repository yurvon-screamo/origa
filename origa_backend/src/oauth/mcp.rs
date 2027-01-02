//! Stateless MCP over Streamable HTTP: `POST /mcp` answers JSON-RPC,
//! GET and DELETE are rejected (the spec allows it for stateless servers).
//! Auth is the OAuth access token, bound to this resource and its client
//! (task origa#3165, slice 4). The shape follows the uwuwu-server host.

pub mod extended;
pub mod tools;

use super::HostState;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};
use std::sync::Arc;

pub const PROTOCOL_VERSION: &str = "2025-06-18";
const MODERN_PROTOCOL_VERSION: &str = "2026-07-28";
const SUPPORTED: [&str; 2] = [MODERN_PROTOCOL_VERSION, PROTOCOL_VERSION];
const META_KEY: &str = "io.modelcontextprotocol/protocolVersion";

mod prompts;

/// The server instructions of the user's language, from the landing canon
/// (`content/assistant/<locale>/instructions.md`, task origa#3165 section 6).
pub fn instructions(lang: super::lang::Lang) -> &'static str {
    match lang {
        super::lang::Lang::En => {
            include_str!("../../../origa_landing/content/assistant/en/instructions.md")
        },
        super::lang::Lang::Ru => {
            include_str!("../../../origa_landing/content/assistant/ru/instructions.md")
        },
        super::lang::Lang::Ko => {
            include_str!("../../../origa_landing/content/assistant/ko/instructions.md")
        },
        super::lang::Lang::Vi => {
            include_str!("../../../origa_landing/content/assistant/vi/instructions.md")
        },
        super::lang::Lang::Ja => {
            include_str!("../../../origa_landing/content/assistant/ja/instructions.md")
        },
    }
}

/// Who a validated bearer token belongs to.
pub struct Caller {
    pub subject: String,
    pub client_id: String,
    pub scopes: Vec<String>,
    /// The language of the request: the native language of a learning row
    /// created for a chat account.
    pub lang: super::lang::Lang,
}

impl Caller {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|granted| granted == scope)
    }
}

pub fn router() -> Router<crate::http::SharedState> {
    Router::new().route("/mcp", post(handle).get(reject).delete(reject))
}

async fn reject(State(app): State<crate::http::SharedState>) -> Response {
    unauthorized(&app.oauth)
}

fn unauthorized(host: &HostState) -> Response {
    let resource = format!("{}/mcp", host.issuer);
    let header = format!(
        "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp\", error=\"invalid_token\"",
        host.issuer
    );
    let _ = resource;
    (
        StatusCode::UNAUTHORIZED,
        [(axum::http::header::WWW_AUTHENTICATE, header)],
        Json(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32001, "message": "invalid_token" } })),
    )
        .into_response()
}

/// Validates the bearer token through the library's introspection: known,
/// unexpired, not removed by a consent revocation (the store cascade deletes
/// the client's tokens for the subject), ours (resource), client registered.
#[allow(clippy::result_large_err)]
pub async fn authenticate(host: &Arc<HostState>, headers: &HeaderMap) -> Result<Caller, Response> {
    use oauth_as::Storage;
    let token = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|v| !v.is_empty())
        .ok_or_else(|| unauthorized(host))?;
    let record = host
        .server
        .introspect(token)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| unauthorized(host))?;
    let subject = record.subject.clone().ok_or_else(|| unauthorized(host))?;
    let resource = format!("{}/mcp", host.issuer);
    if !record.resource.is_empty() && !record.resource.iter().any(|r| r == &resource) {
        return Err(unauthorized(host));
    }
    // The client must still be registered.
    host.server
        .store()
        .get_client(&record.client_id)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| unauthorized(host))?;
    Ok(Caller {
        subject,
        client_id: record.client_id.as_str().to_string(),
        scopes: record
            .scope
            .to_string()
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        lang: super::lang::Lang::from_headers(headers),
    })
}

async fn handle(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Json(message): Json<Value>,
) -> Response {
    let caller = match authenticate(&app.oauth, &headers).await {
        Ok(caller) => caller,
        Err(response) => return response,
    };
    let id = message.get("id").cloned();
    if id.is_none() {
        // Notification: accepted and dropped (stateless server).
        return StatusCode::ACCEPTED.into_response();
    }
    let id = id.unwrap_or(Value::Null);
    let started = std::time::Instant::now();
    let method = message
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(initialize(
            &params,
            super::lang::Lang::from_headers(&headers),
        )),
        "prompts/list" => Ok(prompts::list(super::lang::Lang::from_headers(&headers))),
        "prompts/get" => prompts::get(&params, super::lang::Lang::from_headers(&headers)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools::list()),
        "tools/call" => match Box::pin(tools::call(&app, &caller, &params)).await {
            Ok(outcome) => Ok(outcome.0),
            Err(admin) => Err(admin),
        },
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    if method == "initialize" {
        let mut event = crate::analytics::Event::with_start("mcp_initialize", "/mcp", started);
        if let Err((code, _)) = &result {
            event.outcome = crate::analytics::Outcome::Error;
            event.error_code = Some(format!("rpc_{code}"));
        }
        event.subject = Some(caller.subject.clone());
        event.client_id = Some(caller.client_id.clone());
        event.language = Some(caller.lang.code().to_string());
        app.oauth.analytics.emit(&app.oauth, event).await;
    }
    match result {
        Ok(value) => Json(json!({ "jsonrpc": "2.0", "id": id, "result": value })).into_response(),
        Err((code, text)) => {
            Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": text } }))
                .into_response()
        },
    }
}

fn initialize(params: &Value, lang: super::lang::Lang) -> Value {
    let declared = params
        .get("_meta")
        .and_then(|meta| meta.get(META_KEY).or_else(|| meta.get("protocolVersion")))
        .or_else(|| params.get("protocolVersion"))
        .and_then(Value::as_str);
    let version = declared
        .filter(|v| SUPPORTED.contains(v))
        .unwrap_or(PROTOCOL_VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false }, "prompts": { "listChanged": false } },
        "serverInfo": { "name": "origa", "version": env!("CARGO_PKG_VERSION") },
        "instructions": instructions(lang),
    })
}
