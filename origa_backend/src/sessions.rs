//! The backend's own TrailBase session: one service account pair, owned
//! solely by this process (task origa#3581 round 2). The learning tools
//! read and write `domain_user` rows through it, filtered by the OAuth
//! subject of the caller — never by a token the caller supplied.
//!
//! The service account must be a TrailBase ADMIN (or hold equivalent
//! cross-user record rights): reading and writing `domain_user` rows of
//! every user goes through this one privileged pair, and the
//! `filter[trailbase_id][$eq]` subject taken from the caller's verified
//! OAuth token is the only boundary between users — there is no second
//! per-user token check in TrailBase anymore (task origa#3581, C7 probes
//! this on the production instance).
//!
//! The user's own TrailBase pair is deliberately NOT stored any more:
//! TrailBase rotates the refresh token on every `/refresh`, so two
//! owners of one chain (the application behind its single-flight
//! RefreshGate, and this backend) strand each other — whoever refreshes
//! first kills the other's copy with a 401. The bridge therefore only
//! validates the application-supplied access token (records read) and
//! plants the browser cookie; the service pair rotates here alone,
//! serialized behind one lock, and a fresh login replaces a rejected
//! chain instead of sharing it.

use crate::trailbase::jwt::JwtClaims;
use crate::trailbase::{Session, TrailBase, TrailBaseError};
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Refresh when less than this remains on the access token.
const EXPIRY_MARGIN: i64 = 120;

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("TrailBase is unreachable: {0}")]
    Transport(String),
    #[error(transparent)]
    Upstream(#[from] TrailBaseError),
    #[error("no service session credentials are configured")]
    Missing,
    #[error("the TrailBase refresh token is missing or rejected")]
    RefreshRejected,
    #[error(transparent)]
    Jwt(#[from] crate::trailbase::jwt::JwtError),
}

#[derive(Clone)]
pub struct ServiceSessions {
    trailbase: TrailBase,
    email: Option<String>,
    password: Option<String>,
    current: std::sync::Arc<RwLock<Option<Session>>>,
    flight: std::sync::Arc<tokio::sync::Mutex<()>>,
}

impl std::fmt::Debug for ServiceSessions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ServiceSessions")
    }
}

/// TrailBase `OAuthProviderId` values (proto `config.textproto`); `0` is a
/// password account. Only the providers Origa offers are named.
pub fn provider_name(id: u8) -> &'static str {
    match id {
        9 => "apple",
        12 => "google",
        16 => "yandex",
        _ => "password",
    }
}

impl ServiceSessions {
    pub fn new(trailbase: TrailBase, email: Option<String>, password: Option<String>) -> Self {
        Self {
            trailbase,
            email: email.filter(|v| !v.is_empty()),
            password: password.filter(|v| !v.is_empty()),
            current: std::sync::Arc::new(RwLock::new(None)),
            flight: std::sync::Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    fn cached_fresh(&self) -> Option<Session> {
        let guard = self.current.read().unwrap_or_else(|e| e.into_inner());
        let session = guard.as_ref()?;
        let expires = session.claims.exp.unwrap_or_else(|| {
            // TrailBase always sends `exp`; a token without it gets the
            // historical one-hour assumption instead of refreshing on
            // every call, and the oddity is logged once per process.
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                tracing::warn!("service session token carries no exp claim; assuming one hour");
            });
            now() + 3600
        });
        (expires - now() >= EXPIRY_MARGIN).then(|| session.clone())
    }

    /// The service session, logging in or refreshing (single flight)
    /// when the cached pair is missing or expiring. A rejected refresh
    /// falls back to a fresh password login on the backend's own chain.
    pub async fn session(&self) -> Result<Session, SessionError> {
        if let Some(session) = self.cached_fresh() {
            return Ok(session);
        }
        let _flight = self.flight.lock().await;
        if let Some(session) = self.cached_fresh() {
            return Ok(session);
        }
        let stale = self
            .current
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(refresh_token) = stale.and_then(|s| s.refresh_token) {
            match self.trailbase.refresh(&refresh_token).await {
                Ok(fresh) => {
                    self.store(fresh.clone());
                    return Ok(fresh);
                },
                Err(e) => {
                    tracing::warn!(error = %e, "service session refresh rejected, logging in again");
                },
            }
        }
        let (email, password) = match (&self.email, &self.password) {
            (Some(email), Some(password)) => (email.clone(), password.clone()),
            _ => return Err(SessionError::Missing),
        };
        let fresh = self.login(&email, &password).await?;
        self.store(fresh.clone());
        Ok(fresh)
    }

    fn store(&self, session: Session) {
        *self.current.write().unwrap_or_else(|e| e.into_inner()) = Some(session);
    }

    async fn login(&self, email: &str, password: &str) -> Result<Session, SessionError> {
        let value = self
            .trailbase
            .request_json(
                reqwest::Method::POST,
                "/api/auth/v1/login",
                None,
                None,
                Some(serde_json::json!({ "email": email, "password": password })),
            )
            .await?;
        let auth_token = value
            .get("auth_token")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                SessionError::Transport("service login response carries no auth_token".into())
            })?
            .to_string();
        let claims = JwtClaims::decode(&auth_token)?;
        Ok(Session {
            auth_token,
            refresh_token: value
                .get("refresh_token")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            claims,
        })
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
