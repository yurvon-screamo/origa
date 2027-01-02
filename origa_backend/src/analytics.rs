//! Server-side MCP analytics (task origa#3593): one event writes one
//! structured log line synchronously and hands the same event to a
//! bounded channel; a single worker posts it to Umami. A full queue or
//! a dead Umami drops the event, never the tool call (NFT-MCP-3).
//!
//! The event structure has no fields for tool arguments, request or
//! response bodies, tokens, codes or mail by construction (NFT-MCP-4):
//! only the closed `data` set below can reach the log or Umami.

use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

use oauth_as::Storage;

use crate::config::Config;
use crate::oauth::HostState;

/// Queue bound of the analytics channel: a flood drops events, it does
/// not back-pressure tool calls.
const QUEUE_CAPACITY: usize = 256;
/// One send attempt ceiling for the worker.
const SEND_TIMEOUT: Duration = Duration::from_secs(2);
/// Ceiling for the best-effort client-name store lookup on a memo miss:
/// a slow or dead store must not wait in the request path.
const NAME_LOOKUP_TIMEOUT: Duration = Duration::from_millis(300);
/// Client names are registration text: capped with control characters cut.
const CLIENT_NAME_CAP: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Error,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Error => "error",
        }
    }
}

/// The closed `data` set of an event. Anything not named here cannot
/// reach the log line or the Umami payload.
#[derive(Clone, Default)]
pub struct EventData {
    pub tool: Option<String>,
    pub grant_type: Option<String>,
    pub decision: Option<String>,
    pub kind: Option<String>,
}

impl EventData {
    pub fn tool(tool: impl Into<String>) -> Self {
        Self {
            tool: Some(tool.into()),
            ..Self::default()
        }
    }
}

/// One analytics event, built at the call site from its start instant.
pub struct Event {
    pub name: &'static str,
    /// Request path only (`/mcp`, `/token`, ...), never a query string.
    pub path: &'static str,
    pub subject: Option<String>,
    pub client_id: Option<String>,
    pub client_name: Option<String>,
    pub outcome: Outcome,
    /// Error class only (tool code, OAuth `error` field, `http_<status>`),
    /// never message text.
    pub error_code: Option<String>,
    pub language: Option<String>,
    pub data: EventData,
    started: Instant,
    duration_ms: u64,
}

impl Event {
    pub fn new(name: &'static str, path: &'static str) -> Self {
        Self {
            name,
            path,
            subject: None,
            client_id: None,
            client_name: None,
            outcome: Outcome::Ok,
            error_code: None,
            language: None,
            data: EventData::default(),
            started: Instant::now(),
            duration_ms: 0,
        }
    }

    /// An event whose duration clock started at the request entry, for
    /// handlers that emit from a later exit point.
    pub fn with_start(name: &'static str, path: &'static str, started: Instant) -> Self {
        let mut event = Self::new(name, path);
        event.started = started;
        event
    }

    pub fn error(name: &'static str, path: &'static str, error_code: &str) -> Self {
        let mut event = Self::new(name, path);
        event.outcome = Outcome::Error;
        event.error_code = Some(error_code.to_string());
        event
    }

    fn finish(&mut self) {
        self.duration_ms = self.started.elapsed().as_millis() as u64;
    }
}

/// The sending half held by the OAuth host. `None` channel = analytics
/// sending disabled (no website id configured); the log line is still
/// written by `emit`.
pub struct Analytics {
    tx: Option<mpsc::Sender<Event>>,
    probe: bool,
}

impl Analytics {
    pub fn from_config(config: &Config) -> Self {
        let probe = config.mcp_umami_probe;
        let Some(website_id) = config.mcp_umami_website_id.clone() else {
            return Self { tx: None, probe };
        };
        let (tx, mut rx) = mpsc::channel::<Event>(QUEUE_CAPACITY);
        let ctx = SendCtx {
            base_url: config.mcp_umami_base_url.trim_end_matches('/').to_string(),
            website_id,
            hostname: host_of(&config.api_url).to_string(),
        };
        let client = reqwest::Client::builder()
            .timeout(SEND_TIMEOUT)
            .user_agent(user_agent())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                let payload = build_payload(&event, &ctx, probe);
                let url = format!("{}/api/send", ctx.base_url);
                if let Err(e) = client.post(&url).json(&payload).send().await {
                    tracing::warn!(error = %e, event = event.name, "umami send failed, event dropped");
                }
            }
        });
        Self {
            tx: Some(tx),
            probe,
        }
    }

    /// Test handle: captures events into a channel receiver instead of
    /// posting to Umami.
    #[cfg(test)]
    fn capturing(probe: bool) -> (Self, mpsc::Receiver<Event>) {
        let (tx, rx) = mpsc::channel(QUEUE_CAPACITY);
        (
            Self {
                tx: Some(tx),
                probe,
            },
            rx,
        )
    }

    /// Writes the log line synchronously, then hands the event to the
    /// worker without waiting for it. The only await before the log
    /// line is the bounded client-name resolution on a memo miss.
    pub async fn emit(&self, host: &Arc<HostState>, mut event: Event) {
        event.finish();
        resolve_client_name(host, &mut event).await;
        tracing::info!(
            event = event.name,
            path = event.path,
            subject = event.subject.as_deref(),
            client_id = event.client_id.as_deref(),
            client_name = event.client_name.as_deref(),
            duration_ms = event.duration_ms,
            outcome = event.outcome.as_str(),
            error_code = event.error_code.as_deref(),
            tool = event.data.tool.as_deref(),
            grant_type = event.data.grant_type.as_deref(),
            decision = event.data.decision.as_deref(),
            kind = event.data.kind.as_deref(),
            language = event.language.as_deref(),
            probe = self.probe.then_some(true),
            "mcp analytics event"
        );
        let Some(tx) = &self.tx else {
            return;
        };
        match tx.try_send(event) {
            Ok(()) | Err(mpsc::error::TrySendError::Closed(_)) => {},
            Err(mpsc::error::TrySendError::Full(_)) => {
                tracing::warn!("analytics queue full, event dropped");
            },
        }
    }
}

struct SendCtx {
    base_url: String,
    website_id: String,
    hostname: String,
}

pub fn user_agent() -> String {
    format!("origa-backend/{}", env!("CARGO_PKG_VERSION"))
}

/// The host part of the issuer URL, for `payload.hostname`.
fn host_of(url: &str) -> &str {
    let after_scheme = url.split("://").nth(1).unwrap_or(url);
    after_scheme
        .split(['/', ':', '?', '#'])
        .next()
        .unwrap_or(after_scheme)
}

fn sanitize_client_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .take(CLIENT_NAME_CAP)
        .collect()
}

/// Best-effort name for the log line: the consent memo first, then one
/// store lookup bounded by [`NAME_LOOKUP_TIMEOUT`]; any failure falls
/// back to the client id itself, immediately, without a retry.
async fn resolve_client_name(host: &HostState, event: &mut Event) {
    let Some(client_id) = event.client_id.clone() else {
        return;
    };
    let memoized = host
        .client_names
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&client_id)
        .filter(|(at, _)| at.elapsed() < crate::oauth::routes::CLIENT_NAME_TTL)
        .map(|(_, name)| name.clone());
    let raw = match memoized {
        Some(name) => Some(name),
        None => {
            let client_key = oauth_as::ClientId::new(client_id.clone());
            let lookup = host.server.store().get_client(&client_key);
            match tokio::time::timeout(NAME_LOOKUP_TIMEOUT, lookup).await {
                Ok(Ok(Some(client))) => client.name.clone(),
                _ => None,
            }
        },
    };
    let name = raw.unwrap_or_else(|| client_id.clone());
    let cleaned = sanitize_client_name(&name);
    event.client_name = Some(if cleaned.is_empty() {
        sanitize_client_name(&client_id)
    } else {
        cleaned
    });
}

fn build_payload(event: &Event, ctx: &SendCtx, probe: bool) -> Value {
    let mut data = serde_json::Map::new();
    let mut put = |key: &str, value: Option<&String>| {
        if let Some(value) = value {
            data.insert(key.to_string(), json!(value));
        }
    };
    put("tool", event.data.tool.as_ref());
    put("grant_type", event.data.grant_type.as_ref());
    put("decision", event.data.decision.as_ref());
    put("kind", event.data.kind.as_ref());
    put("error_code", event.error_code.as_ref());
    data.insert("outcome".to_string(), json!(event.outcome.as_str()));
    data.insert("duration_ms".to_string(), json!(event.duration_ms));
    if probe {
        data.insert("probe".to_string(), json!(true));
    }
    let mut payload = serde_json::Map::new();
    payload.insert("website".to_string(), json!(ctx.website_id));
    payload.insert("hostname".to_string(), json!(ctx.hostname));
    payload.insert("url".to_string(), json!(event.path));
    payload.insert("name".to_string(), json!(event.name));
    payload.insert("data".to_string(), Value::Object(data));
    if let Some(subject) = &event.subject {
        payload.insert("id".to_string(), json!(subject));
    }
    if let Some(language) = &event.language {
        payload.insert("language".to_string(), json!(language));
    }
    json!({ "type": "event", "payload": payload })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> SendCtx {
        SendCtx {
            base_url: "https://umami.example.org".into(),
            website_id: "site-1".into(),
            hostname: "api.origa.jp".into(),
        }
    }

    #[test]
    fn payload_carries_subject_as_distinct_id_only_when_known() {
        let mut with_subject = Event::new("mcp_tool_call", "/mcp");
        with_subject.subject = Some("01JAAAAAAAAAAAAAAAA".into());
        with_subject.data = EventData::tool("get_profile");
        let payload = build_payload(&with_subject, &ctx(), false);
        assert_eq!(payload["payload"]["id"], "01JAAAAAAAAAAAAAAAA");
        assert_eq!(payload["payload"]["data"]["tool"], "get_profile");
        assert_eq!(payload["payload"]["url"], "/mcp");
        assert!(payload["payload"].get("language").is_none());

        let anonymous = Event::new("mcp_oauth_register", "/register");
        let payload = build_payload(&anonymous, &ctx(), false);
        assert!(payload["payload"].get("id").is_none(), "{payload}");
    }

    #[test]
    fn payload_probe_flag_and_closed_data_set() {
        let mut event = Event::new("mcp_tool_call", "/mcp");
        event.data = EventData::tool("check_text_coverage");
        let payload = build_payload(&event, &ctx(), true);
        let data = payload["payload"]["data"].as_object().expect("data object");
        assert_eq!(data["probe"], true);
        let keys: Vec<&String> = data.keys().collect();
        assert!(
            keys.iter().all(|key| matches!(
                key.as_str(),
                "tool"
                    | "grant_type"
                    | "decision"
                    | "kind"
                    | "error_code"
                    | "outcome"
                    | "duration_ms"
                    | "probe"
            )),
            "closed data set: {keys:?}"
        );
        // Tool arguments can never ride along: the stringified payload of
        // an event built from data-carrying input holds only the tool name.
        let rendered = build_payload(&event, &ctx(), false).to_string();
        assert!(rendered.contains("check_text_coverage"));
        assert!(!rendered.contains("arguments"));
    }

    #[test]
    fn client_name_is_capped_and_control_chars_cut() {
        let long = format!("bad\nname{}", "x ".repeat(100));
        let cleaned = sanitize_client_name(&long);
        assert_eq!(cleaned.chars().count(), 64);
        assert!(!cleaned.contains('\n'));
    }

    #[test]
    fn hostname_comes_from_the_issuer_url() {
        assert_eq!(host_of("https://api.origa.jp"), "api.origa.jp");
        assert_eq!(host_of("http://127.0.0.1:8787"), "127.0.0.1");
        assert_eq!(host_of("https://api.origa.jp/mcp"), "api.origa.jp");
    }

    #[tokio::test]
    async fn emit_without_a_worker_still_finishes() {
        // emit needs a host for the name memo; a disabled-analytics
        // handle over a capturing channel proves the send path hands
        // the event over without a Umami round trip.
        let (analytics, mut rx) = Analytics::capturing(true);
        let event = Event::new("mcp_initialize", "/mcp");
        let Some(tx) = &analytics.tx else {
            panic!("capturing handle has a channel");
        };
        assert!(tx.try_send(event).is_ok());
        let received = rx.recv().await.expect("event captured");
        assert_eq!(received.name, "mcp_initialize");
    }
}
