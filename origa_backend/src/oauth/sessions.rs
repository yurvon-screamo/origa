//! Browser sessions for the OAuth pages: the login session, one-shot
//! consent approvals and pending provider logins. In-memory with TTLs,
//! mirroring the uwuwu-server host (task origa#3165).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SESSION_COOKIE: &str = "origa_session";
pub const PENDING_COOKIE: &str = "origa_pending";
const SESSION_TTL: Duration = Duration::from_secs(24 * 3600);
const PENDING_TTL: Duration = Duration::from_secs(10 * 60);

/// What the user decided on a consent screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Deny,
    Approve,
    Remember,
}

pub struct SessionRow {
    /// TrailBase user id, also the OAuth subject.
    pub subject: String,
    pub csrf: String,
    pub approvals: Vec<(String, Decision)>,
    created: Instant,
}

pub struct PendingLogin {
    pub verifier: String,
    pub next: String,
    created: Instant,
}

#[derive(Default)]
pub struct Sessions {
    map: Mutex<HashMap<String, SessionRow>>,
    pending: Mutex<HashMap<String, PendingLogin>>,
}

impl Sessions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&self, subject: String) -> String {
        self.purge();
        let sid = uuid::Uuid::new_v4().to_string();
        self.map.lock().unwrap_or_else(|e| e.into_inner()).insert(
            sid.clone(),
            SessionRow {
                subject,
                csrf: uuid::Uuid::new_v4().to_string(),
                approvals: Vec::new(),
                created: Instant::now(),
            },
        );
        sid
    }

    pub fn subject(&self, sid: &str) -> Option<String> {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(sid)
            .map(|row| row.subject.clone())
    }

    pub fn csrf(&self, sid: &str) -> Option<String> {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(sid)
            .map(|row| row.csrf.clone())
    }

    pub fn valid_csrf(&self, sid: &str, token: &str) -> bool {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(sid)
            .is_some_and(|row| row.csrf == token)
    }

    pub fn record_approval(&self, sid: &str, key: String, decision: Decision) {
        if let Some(row) = self
            .map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_mut(sid)
        {
            row.approvals.retain(|(k, _)| *k != key);
            row.approvals.push((key, decision));
            row.csrf = uuid::Uuid::new_v4().to_string();
        }
    }

    /// Takes a one-shot approval for the key, if the user already decided.
    pub fn take_approval(&self, sid: &str, key: &str) -> Option<Decision> {
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        let row = map.get_mut(sid)?;
        let pos = row.approvals.iter().position(|(k, _)| k == key)?;
        Some(row.approvals.swap_remove(pos).1)
    }

    pub fn drop(&self, sid: &str) {
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(sid);
    }

    pub fn start_pending(&self, verifier: String, next: String) -> String {
        self.purge();
        let id = uuid::Uuid::new_v4().to_string();
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                id.clone(),
                PendingLogin {
                    verifier,
                    next,
                    created: Instant::now(),
                },
            );
        id
    }

    pub fn take_pending(&self, id: &str) -> Option<PendingLogin> {
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
    }

    fn purge(&self) {
        let now = Instant::now();
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, row| now.duration_since(row.created) < SESSION_TTL);
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, row| now.duration_since(row.created) < PENDING_TTL);
    }
}

/// The approval key: client plus the exact scope string of the request.
pub fn approval_key(client_id: &str, scope: &str) -> String {
    format!("{client_id}\n{scope}")
}

/// Reads one cookie from the headers.
pub fn cookie(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    raw.split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.trim().to_string())
}

/// A same-origin path the browser may be sent to after login.
pub fn sanitize_next(next: Option<&str>) -> String {
    match next {
        Some(value)
            if value.starts_with('/') && !value.starts_with("//") && !value.contains('\\') =>
        {
            value.to_string()
        },
        _ => "/oauth/connections".to_string(),
    }
}
