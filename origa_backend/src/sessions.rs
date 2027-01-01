//! Stored TrailBase sessions: one row per TrailBase user, tokens encrypted
//! at rest, refreshed when the access token is about to expire.

use crate::db::Db;
use crate::secrets::Cipher;
use crate::trailbase::jwt::JwtClaims;
use crate::trailbase::{Session, TrailBase, TrailBaseError};
use deadpool_postgres::Client;
use std::time::{SystemTime, UNIX_EPOCH};

/// Refresh when less than this remains on the access token.
const EXPIRY_MARGIN: i64 = 120;
/// TrailBase issues refresh tokens for 30 days (`refresh_token_ttl_sec`).
const REFRESH_TTL_SECS: i64 = 30 * 24 * 3600;

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("database connection failed: {0}")]
    Connect(String),
    #[error("database query failed: {0}")]
    Query(String),
    #[error(transparent)]
    Upstream(#[from] TrailBaseError),
    #[error("no session is stored for this user")]
    Missing,
    #[error("the TrailBase refresh token is missing or rejected")]
    RefreshRejected,
    #[error(transparent)]
    Cipher(#[from] crate::secrets::CipherError),
    #[error(transparent)]
    Jwt(#[from] crate::trailbase::jwt::JwtError),
}

#[derive(Clone)]
pub struct SessionStore {
    pool: deadpool_postgres::Pool,
    cipher: Cipher,
    trailbase: TrailBase,
}

impl std::fmt::Debug for SessionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionStore")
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

impl SessionStore {
    pub fn new(db: &Db, cipher: Cipher, trailbase: TrailBase) -> Self {
        Self {
            pool: db.pool().clone(),
            cipher,
            trailbase,
        }
    }

    /// Stores or replaces the session of a TrailBase user.
    pub async fn save(&self, session: &Session) -> Result<(), SessionError> {
        let client = self.client().await?;
        let now = now();
        let access_expires_at = session.claims.exp.unwrap_or(now + 3600).max(now);
        let refresh = session.refresh_token.clone().unwrap_or_default();
        let query = "INSERT INTO trailbase_user (
                trailbase_id, provider, email, email_verified, access_token, refresh_token,
                access_expires_at, refresh_expires_at, created_at, updated_at
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9)
             ON CONFLICT (trailbase_id) DO UPDATE SET
                provider = EXCLUDED.provider, email = EXCLUDED.email,
                email_verified = EXCLUDED.email_verified, access_token = EXCLUDED.access_token,
                refresh_token = EXCLUDED.refresh_token,
                access_expires_at = EXCLUDED.access_expires_at,
                refresh_expires_at = EXCLUDED.refresh_expires_at,
                updated_at = EXCLUDED.updated_at";
        client
            .execute(
                query,
                &[
                    &session.claims.sub,
                    &provider_name(session.claims.provider),
                    &session.claims.email,
                    &email_verified(session),
                    &self.cipher.encrypt(session.auth_token.as_bytes())?,
                    &self.cipher.encrypt(refresh.as_bytes())?,
                    &access_expires_at,
                    &(now + REFRESH_TTL_SECS),
                    &now,
                ],
            )
            .await
            .map_err(|e| SessionError::Query(e.to_string()))?;
        Ok(())
    }

    /// Returns a session with a usable access token, refreshing it when it
    /// is about to expire. A rejected refresh surfaces as `RefreshRejected`.
    pub async fn load(&self, trailbase_id: &str) -> Result<Session, SessionError> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT access_token, refresh_token, access_expires_at FROM trailbase_user
                 WHERE trailbase_id = $1",
                &[&trailbase_id],
            )
            .await
            .map_err(|e| SessionError::Query(e.to_string()))?;
        let row = row.ok_or(SessionError::Missing)?;
        let access_token = self.decrypt_text(row.get("access_token"))?;
        let claims = JwtClaims::decode(&access_token)?;
        let refresh_token = self.decrypt_text(row.get("refresh_token"))?;
        let mut session = Session {
            auth_token: access_token,
            refresh_token: (!refresh_token.is_empty()).then_some(refresh_token),
            claims,
        };
        if row.get::<_, i64>("access_expires_at") - now() < EXPIRY_MARGIN {
            session = self.refresh(trailbase_id, &session).await?;
        }
        Ok(session)
    }

    async fn refresh(
        &self,
        trailbase_id: &str,
        session: &Session,
    ) -> Result<Session, SessionError> {
        let refresh_token = session
            .refresh_token
            .clone()
            .ok_or(SessionError::RefreshRejected)?;
        let refreshed = match self.trailbase.refresh(&refresh_token).await {
            Ok(refreshed) => refreshed,
            Err(
                TrailBaseError::Status { status: 401, .. }
                | TrailBaseError::Status { status: 403, .. },
            ) => {
                return Err(SessionError::RefreshRejected);
            },
            Err(e) => return Err(e.into()),
        };
        if refreshed.claims.sub != trailbase_id {
            return Err(SessionError::RefreshRejected);
        }
        self.save(&refreshed).await?;
        Ok(refreshed)
    }

    fn decrypt_text(&self, blob: Vec<u8>) -> Result<String, SessionError> {
        let bytes = self.cipher.decrypt(&blob)?;
        String::from_utf8(bytes).map_err(|_| crate::secrets::CipherError::Decrypt.into())
    }

    async fn client(&self) -> Result<Client, SessionError> {
        self.pool
            .get()
            .await
            .map_err(|e| SessionError::Connect(e.to_string()))
    }
}

/// TrailBase refuses an unverified OAuth user, so a provider login is
/// verified by construction; a password account is not until the email is
/// confirmed, which the JWT does not carry.
fn email_verified(session: &Session) -> bool {
    session.claims.provider != 0
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
