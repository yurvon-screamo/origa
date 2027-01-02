//! Browser sessions of the OAuth host: the login session planted by the
//! cross-origin bridge (`POST /oauth/session`) and the one-shot consent
//! approvals keyed by subject (the consent JSON call authenticates with a
//! TrailBase Bearer token, not with this cookie, so approvals cannot hang
//! off the browser session row). In-memory with TTLs, mirroring the
//! uwuwu-server host (task origa#3165).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SESSION_COOKIE: &str = "origa_session";
const SESSION_TTL: Duration = Duration::from_secs(24 * 3600);
const APPROVAL_TTL: Duration = Duration::from_secs(10 * 60);

/// Cookie lifetime of the browser session, in seconds.
pub const SESSION_MAX_AGE_SECS: u64 = 24 * 3600;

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
    created: Instant,
}

struct ApprovalRow {
    decision: Decision,
    recorded: Instant,
}

#[derive(Default)]
pub struct Sessions {
    map: Mutex<HashMap<String, SessionRow>>,
    approvals: Mutex<HashMap<String, Vec<(String, ApprovalRow)>>>,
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

    /// Records a one-shot consent decision for the subject; a fresh
    /// decision replaces the pending one for the same key.
    pub fn record_approval(&self, subject: &str, key: String, decision: Decision) {
        let mut approvals = self.approvals.lock().unwrap_or_else(|e| e.into_inner());
        let rows = approvals.entry(subject.to_string()).or_default();
        rows.retain(|(k, row)| *k != key && row.recorded.elapsed() < APPROVAL_TTL);
        rows.push((
            key,
            ApprovalRow {
                decision,
                recorded: Instant::now(),
            },
        ));
    }

    /// Takes a one-shot approval for the key, if the user already decided
    /// and the decision has not expired.
    pub fn take_approval(&self, subject: &str, key: &str) -> Option<Decision> {
        let mut approvals = self.approvals.lock().unwrap_or_else(|e| e.into_inner());
        let rows = approvals.get_mut(subject)?;
        rows.retain(|(_, row)| row.recorded.elapsed() < APPROVAL_TTL);
        let pos = rows.iter().position(|(k, _)| k == key)?;
        Some(rows.swap_remove(pos).1.decision)
    }

    fn purge(&self) {
        let now = Instant::now();
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, row| now.duration_since(row.created) < SESSION_TTL);
        self.approvals
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, rows| {
                rows.retain(|(_, row)| now.duration_since(row.recorded) < APPROVAL_TTL);
                !rows.is_empty()
            });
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
