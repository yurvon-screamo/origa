//! Postgres-backed `oauth-as` storage.
//!
//! Every record lives in Postgres and survives a restart: client
//! registrations and consents as JSON, and (owner's decision of 2027-01-01,
//! task origa#3165) authorization codes, access tokens, refresh chains and
//! PAR handles sealed with AES-256-GCM under `SECRET_KEY`. The library's
//! `MemoryStorage` stays as the in-process image: it owns the cascade
//! semantics (consent revocation, family revocation, rotation), and every
//! mutation is written through to the database after it lands there. On
//! start the sealed records are replayed into the image, so a restarted
//! process keeps answering for the tokens it issued before.
//!
//! No column carries a secret in plain text: the key column is the SHA-256
//! of the token, code or handle, and the columns beside the sealed blob
//! (client, subject, family, expiry) only serve the cascades and the expiry
//! sweep. A row that no longer decrypts (the key was rotated) is dropped
//! with a warning: the client signs in again, the service starts.

use crate::db::Db;
use crate::secrets::Cipher;
use oauth_as::device::DeviceGrantState;
use oauth_as::store::{MemoryStorage, Storage, StorageError};
use oauth_as::{
    AuthorizationCodeRecord, Client, ClientId, DeviceGrant, IssuedToken, RefreshTokenRecord,
    WriteOutcome,
};
use serde_json::Value;
use sha2::Sha256;
use std::fmt;
use std::sync::Arc;

#[derive(Clone)]
pub struct PgStorage {
    pool: deadpool_postgres::Pool,
    cipher: Cipher,
    inner: Arc<MemoryStorage>,
}

/// The record kinds that carry a secret and are sealed at rest.
const SEALED_KINDS: [&str; 4] = ["refresh", "token", "code", "par"];

/// What the write-through needs to know about a volatile record besides
/// its sealed body.
struct Volatile<'a> {
    kind: &'a str,
    key: &'a str,
    client_id: &'a str,
    subject: Option<&'a str>,
    family_id: Option<&'a str>,
    expires_at: Option<std::time::SystemTime>,
}

impl fmt::Debug for PgStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PgStorage")
    }
}

impl PgStorage {
    /// Opens the store and replays every persisted record into the
    /// in-process image: clients, consents, then the sealed codes, tokens,
    /// refresh chains and PAR handles.
    pub async fn open(db: &Db, cipher: Cipher) -> Result<Self, StorageError> {
        let storage = Self {
            pool: db.pool().clone(),
            cipher,
            inner: Arc::new(MemoryStorage::new()),
        };
        storage.load().await?;
        Ok(storage)
    }

    async fn load(&self) -> Result<(), StorageError> {
        let client = self.client().await?;
        for row in client
            .query("SELECT record FROM oauth_client", &[])
            .await
            .map_err(db_err)?
        {
            let value: Value = row.get(0);
            let record: Client = serde_json::from_value(value)
                .map_err(|e| StorageError::new(format!("stored client: {e}")))?;
            self.inner.put_client(record).await?;
        }
        for row in client
            .query(
                "SELECT record FROM oauth_record WHERE kind = 'consent'",
                &[],
            )
            .await
            .map_err(db_err)?
        {
            let value: Value = row.get(0);
            let record: oauth_as::consent::ConsentRecord = serde_json::from_value(value)
                .map_err(|e| StorageError::new(format!("stored consent: {e}")))?;
            self.inner.put_consent(record).await?;
        }
        for kind in SEALED_KINDS {
            let mut records = Vec::new();
            for row in self
                .client()
                .await?
                .query(
                    "SELECT key, sealed FROM oauth_record WHERE kind = $1 AND sealed IS NOT NULL
                     ORDER BY key",
                    &[&kind],
                )
                .await
                .map_err(db_err)?
            {
                let key: String = row.get(0);
                let sealed: Vec<u8> = row.get(1);
                let value = match self
                    .cipher
                    .decrypt(&sealed)
                    .map_err(|e| e.to_string())
                    .and_then(|plain| {
                        serde_json::from_slice::<Value>(&plain).map_err(|e| e.to_string())
                    }) {
                    Ok(value) => value,
                    Err(reason) => {
                        // Sealed under another key, or damaged: the record is
                        // unusable for good. It goes, the client signs in
                        // again; the service starts.
                        tracing::warn!(
                            kind,
                            key,
                            reason,
                            "a sealed OAuth record cannot be read and is dropped"
                        );
                        self.forget_volatile_raw(kind, &key).await?;
                        continue;
                    },
                };
                records.push((key, value));
            }
            for (key, value) in records {
                match kind {
                    "refresh" => {
                        let record: RefreshTokenRecord = serde_json::from_value(value)
                            .map_err(|e| StorageError::new(format!("stored refresh {key}: {e}")))?;
                        let _ = self.inner.put_refresh_token(record).await?;
                    },
                    "token" => {
                        let record: IssuedToken = serde_json::from_value(value)
                            .map_err(|e| StorageError::new(format!("stored token {key}: {e}")))?;
                        let _ = self.inner.put_token(record).await?;
                    },
                    "code" => {
                        let record: AuthorizationCodeRecord = serde_json::from_value(value)
                            .map_err(|e| StorageError::new(format!("stored code {key}: {e}")))?;
                        self.inner.put_authorization_code(record).await?;
                    },
                    _ => {
                        let record: oauth_as::par::PushedAuthorizationRequest =
                            serde_json::from_value(value)
                                .map_err(|e| StorageError::new(format!("stored par {key}: {e}")))?;
                        let _ = self.inner.put_pushed_authorization_request(record).await?;
                    },
                }
            }
        }
        Ok(())
    }

    async fn client(&self) -> Result<deadpool_postgres::Client, StorageError> {
        self.pool.get().await.map_err(db_err)
    }

    async fn persist_client(&self, client: &Client) -> Result<(), StorageError> {
        let client_id = client.client_id.as_str().to_string();
        let record = serde_json::to_value(client)
            .map_err(|e| StorageError::new(format!("client does not serialize: {e}")))?;
        self.client()
            .await?
            .execute(
                "INSERT INTO oauth_client (client_id, record) VALUES ($1, $2)
                 ON CONFLICT (client_id) DO UPDATE SET record = EXCLUDED.record",
                &[&client_id, &record],
            )
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn persist_consent(
        &self,
        record: &oauth_as::consent::ConsentRecord,
    ) -> Result<(), StorageError> {
        let value = serde_json::to_value(record)
            .map_err(|e| StorageError::new(format!("consent does not serialize: {e}")))?;
        let key = record.consent_id.to_string();
        self.client()
            .await?
            .execute(
                "INSERT INTO oauth_record (kind, key, record) VALUES ('consent', $1, $2)
                 ON CONFLICT (kind, key) DO UPDATE SET record = EXCLUDED.record",
                &[&key, &value],
            )
            .await
            .map_err(db_err)?;
        Ok(())
    }
}

impl PgStorage {
    /// Write-through of one volatile record: the body sealed, the lookup
    /// columns plain.
    async fn persist_volatile(
        &self,
        record: &Volatile<'_>,
        value: &Value,
    ) -> Result<(), StorageError> {
        let plain = serde_json::to_vec(value).map_err(|e| {
            StorageError::new(format!("{} record does not serialize: {e}", record.kind))
        })?;
        let sealed = self.cipher.encrypt(&plain).map_err(|e| {
            StorageError::new(format!("{} record cannot be sealed: {e}", record.kind))
        })?;
        let expires_at = record.expires_at.map(chrono::DateTime::<chrono::Utc>::from);
        self.client()
            .await?
            .execute(
                "INSERT INTO oauth_record (kind, key, record, expires_at, sealed, client_id, subject, family_id)
                 VALUES ($1, $2, '{}'::jsonb, $3, $4, $5, $6, $7)
                 ON CONFLICT (kind, key) DO UPDATE SET
                   record = EXCLUDED.record, expires_at = EXCLUDED.expires_at, sealed = EXCLUDED.sealed,
                   client_id = EXCLUDED.client_id, subject = EXCLUDED.subject, family_id = EXCLUDED.family_id",
                &[
                    &record.kind,
                    &key_hash(record.key),
                    &expires_at,
                    &sealed,
                    &record.client_id,
                    &record.subject,
                    &record.family_id,
                ],
            )
            .await
            .map_err(db_err)?;
        Ok(())
    }

    /// Forgets by the secret itself (hashed here).
    async fn forget_volatile(&self, kind: &str, secret: &str) -> Result<(), StorageError> {
        self.forget_volatile_raw(kind, &key_hash(secret)).await
    }

    /// Forgets by the stored key.
    async fn forget_volatile_raw(&self, kind: &str, key: &str) -> Result<(), StorageError> {
        self.client()
            .await?
            .execute(
                "DELETE FROM oauth_record WHERE kind = $1 AND key = $2",
                &[&kind, &key],
            )
            .await
            .map_err(db_err)?;
        Ok(())
    }

    /// The library's cascades remove whole groups from the image; the same
    /// groups go from the database by their plain columns.
    async fn forget_volatile_where(
        &self,
        sql: &str,
        params: &[&(dyn tokio_postgres::types::ToSql + Sync)],
    ) -> Result<(), StorageError> {
        self.client()
            .await?
            .execute(sql, params)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn persist_code(&self, record: &AuthorizationCodeRecord) -> Result<(), StorageError> {
        self.persist_volatile(
            &Volatile {
                kind: "code",
                key: &record.code,
                client_id: record.client_id.as_str(),
                subject: Some(record.subject.as_str()),
                family_id: None,
                expires_at: Some(record.expires_at),
            },
            &serde_json::to_value(record).map_err(|e| StorageError::new(format!("code: {e}")))?,
        )
        .await
    }

    async fn persist_par(
        &self,
        record: &oauth_as::par::PushedAuthorizationRequest,
    ) -> Result<(), StorageError> {
        self.persist_volatile(
            &Volatile {
                kind: "par",
                key: &record.request_uri,
                client_id: record.client_id.as_str(),
                subject: None,
                family_id: None,
                expires_at: Some(record.expires_at),
            },
            &serde_json::to_value(record).map_err(|e| StorageError::new(format!("par: {e}")))?,
        )
        .await
    }

    async fn persist_token(&self, record: &IssuedToken) -> Result<(), StorageError> {
        self.persist_volatile(
            &Volatile {
                kind: "token",
                key: &record.access_token,
                client_id: record.client_id.as_str(),
                subject: record.subject.as_deref(),
                family_id: record.family_id.as_deref(),
                expires_at: Some(record.expires_at),
            },
            &serde_json::to_value(record).map_err(|e| StorageError::new(format!("token: {e}")))?,
        )
        .await
    }

    async fn persist_refresh(&self, record: &RefreshTokenRecord) -> Result<(), StorageError> {
        self.persist_volatile(
            &Volatile {
                kind: "refresh",
                key: &record.refresh_token,
                client_id: record.client_id.as_str(),
                subject: record.subject.as_deref(),
                family_id: Some(&record.family_id),
                expires_at: record.expires_at,
            },
            &serde_json::to_value(record)
                .map_err(|e| StorageError::new(format!("refresh: {e}")))?,
        )
        .await
    }
}

/// The database key of a secret: its SHA-256, hex. The token, the code and
/// the PAR handle never reach the database as plain text, neither in the
/// sealed body's columns nor in the key.
fn key_hash(secret: &str) -> String {
    use sha2::Digest;
    Sha256::digest(secret.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn db_err(e: impl std::fmt::Display) -> StorageError {
    StorageError::new(format!("postgres: {e}"))
}

impl Storage for PgStorage {
    async fn get_client(&self, client_id: &ClientId) -> Result<Option<Arc<Client>>, StorageError> {
        self.inner.get_client(client_id).await
    }
    async fn put_client(&self, client: Client) -> Result<(), StorageError> {
        self.persist_client(&client).await?;
        self.inner.put_client(client).await
    }

    async fn compare_and_swap_client(
        &self,
        expected: &Client,
        updated: Client,
    ) -> Result<bool, StorageError> {
        let swapped = self
            .inner
            .compare_and_swap_client(expected, updated.clone())
            .await?;
        if swapped {
            self.persist_client(&updated).await?;
        }
        Ok(swapped)
    }

    async fn delete_client(
        &self,
        client_id: &ClientId,
        window: oauth_as::store::RevocationWindow,
    ) -> Result<bool, StorageError> {
        let existed = self.inner.delete_client(client_id, window).await?;
        self.client()
            .await?
            .execute(
                "DELETE FROM oauth_client WHERE client_id = $1",
                &[&client_id.as_str()],
            )
            .await
            .map_err(db_err)?;
        self.client()
            .await?
            .execute(
                "DELETE FROM oauth_record WHERE kind = 'consent' AND (record ->> 'client_id') = $1",
                &[&client_id.as_str()],
            )
            .await
            .map_err(db_err)?;
        // The library's delete_client cascade removes the client's codes,
        // tokens, refresh chains and PAR handles from the image.
        self.forget_volatile_where(
            "DELETE FROM oauth_record WHERE kind = ANY($1) AND client_id = $2",
            &[&SEALED_KINDS.to_vec(), &client_id.as_str()],
        )
        .await?;
        Ok(existed)
    }

    async fn put_device_grant(&self, grant: DeviceGrant) -> Result<(), StorageError> {
        self.inner.put_device_grant(grant).await
    }
    async fn get_device_grant(
        &self,
        device_code: &str,
    ) -> Result<Option<DeviceGrant>, StorageError> {
        self.inner.get_device_grant(device_code).await
    }
    async fn find_device_grant_by_user_code(
        &self,
        normalized_user_code: &str,
    ) -> Result<Option<DeviceGrant>, StorageError> {
        self.inner
            .find_device_grant_by_user_code(normalized_user_code)
            .await
    }
    async fn take_device_grant(
        &self,
        device_code: &str,
    ) -> Result<Option<DeviceGrant>, StorageError> {
        self.inner.take_device_grant(device_code).await
    }
    async fn compare_and_swap_device_grant(
        &self,
        expected: &DeviceGrantState,
        updated: DeviceGrant,
    ) -> Result<bool, StorageError> {
        self.inner
            .compare_and_swap_device_grant(expected, updated)
            .await
    }
    async fn put_authorization_code(
        &self,
        record: AuthorizationCodeRecord,
    ) -> Result<(), StorageError> {
        self.persist_code(&record).await?;
        self.inner.put_authorization_code(record).await
    }
    async fn compare_and_swap_authorization_code(
        &self,
        expected: &oauth_as::authorization::AuthorizationCodeState,
        updated: AuthorizationCodeRecord,
    ) -> Result<bool, StorageError> {
        let swapped = self
            .inner
            .compare_and_swap_authorization_code(expected, updated.clone())
            .await?;
        if swapped {
            self.persist_code(&updated).await?;
        }
        Ok(swapped)
    }
    async fn take_authorization_code(
        &self,
        code: &str,
    ) -> Result<Option<AuthorizationCodeRecord>, StorageError> {
        // Database first: a failed delete leaves the image untouched and
        // the client retries, instead of a spent code coming back after a
        // restart.
        self.forget_volatile("code", code).await?;
        self.inner.take_authorization_code(code).await
    }
    async fn put_pushed_authorization_request(
        &self,
        record: oauth_as::par::PushedAuthorizationRequest,
    ) -> Result<WriteOutcome, StorageError> {
        self.persist_par(&record).await?;
        self.inner.put_pushed_authorization_request(record).await
    }
    async fn take_pushed_authorization_request(
        &self,
        request_uri: &str,
    ) -> Result<Option<oauth_as::par::PushedAuthorizationRequest>, StorageError> {
        self.forget_volatile("par", request_uri).await?;
        self.inner
            .take_pushed_authorization_request(request_uri)
            .await
    }
    async fn put_token(&self, token: IssuedToken) -> Result<WriteOutcome, StorageError> {
        self.persist_token(&token).await?;
        self.inner.put_token(token).await
    }
    async fn get_token(
        &self,
        access_token: &str,
    ) -> Result<Option<Arc<IssuedToken>>, StorageError> {
        self.inner.get_token(access_token).await
    }
    async fn delete_token(&self, access_token: &str) -> Result<(), StorageError> {
        self.forget_volatile("token", access_token).await?;
        self.inner.delete_token(access_token).await
    }
    async fn put_refresh_token(
        &self,
        record: RefreshTokenRecord,
    ) -> Result<WriteOutcome, StorageError> {
        self.persist_refresh(&record).await?;
        self.inner.put_refresh_token(record).await
    }
    async fn get_refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<Option<Arc<RefreshTokenRecord>>, StorageError> {
        self.inner.get_refresh_token(refresh_token).await
    }
    async fn rotate_refresh_token(
        &self,
        expected: &RefreshTokenRecord,
        spent: &RefreshTokenRecord,
        access: &IssuedToken,
        next: Option<&RefreshTokenRecord>,
    ) -> Result<bool, StorageError> {
        let swapped = self
            .inner
            .rotate_refresh_token(expected, spent, access, next)
            .await?;
        if swapped {
            self.persist_refresh(spent).await?;
            self.persist_token(access).await?;
            if let Some(next) = next {
                self.persist_refresh(next).await?;
            }
        }
        Ok(swapped)
    }
    async fn take_refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<Option<RefreshTokenRecord>, StorageError> {
        self.forget_volatile("refresh", refresh_token).await?;
        self.inner.take_refresh_token(refresh_token).await
    }

    async fn revoke_token_family(
        &self,
        family_id: &str,
        window: oauth_as::store::RevocationWindow,
    ) -> Result<u64, StorageError> {
        let count = self.inner.revoke_token_family(family_id, window).await?;
        self.forget_volatile_where(
            "DELETE FROM oauth_record WHERE kind IN ('token', 'refresh') AND family_id = $1",
            &[&family_id],
        )
        .await?;
        Ok(count)
    }
    async fn put_consent(
        &self,
        record: oauth_as::consent::ConsentRecord,
    ) -> Result<(), StorageError> {
        self.persist_consent(&record).await?;
        self.inner.put_consent(record).await
    }

    async fn compare_and_swap_consent(
        &self,
        expected: Option<&oauth_as::consent::ConsentRecord>,
        updated: oauth_as::consent::ConsentRecord,
    ) -> Result<bool, StorageError> {
        let swapped = self
            .inner
            .compare_and_swap_consent(expected, updated.clone())
            .await?;
        if swapped {
            if let Some(old) = expected {
                if old.consent_id != updated.consent_id {
                    let old_key = old.consent_id.to_string();
                    self.client()
                        .await?
                        .execute(
                            "DELETE FROM oauth_record WHERE kind = 'consent' AND key = $1",
                            &[&old_key],
                        )
                        .await
                        .map_err(db_err)?;
                }
            }
            self.persist_consent(&updated).await?;
        }
        Ok(swapped)
    }

    async fn get_consent(
        &self,
        consent_id: &str,
    ) -> Result<Option<Arc<oauth_as::consent::ConsentRecord>>, StorageError> {
        self.inner.get_consent(consent_id).await
    }
    async fn find_consent(
        &self,
        client_id: &ClientId,
        subject: &str,
    ) -> Result<Option<Arc<oauth_as::consent::ConsentRecord>>, StorageError> {
        self.inner.find_consent(client_id, subject).await
    }
    async fn consents_for_subject(
        &self,
        subject: &str,
    ) -> Result<Vec<Arc<oauth_as::consent::ConsentRecord>>, StorageError> {
        self.inner.consents_for_subject(subject).await
    }
    async fn revoke_consent(
        &self,
        consent_id: &str,
        window: oauth_as::store::RevocationWindow,
    ) -> Result<u64, StorageError> {
        // The image's cascade needs the record: read it before it goes.
        let consent = self.inner.get_consent(consent_id).await?;
        let count = self.inner.revoke_consent(consent_id, window).await?;
        // The cascade removed the client's codes, tokens, refresh chains and
        // PAR handles of this subject from the image; the same rows go here.
        if let Some(consent) = consent {
            self.forget_volatile_where(
                "DELETE FROM oauth_record WHERE kind = ANY($1) AND client_id = $2 AND subject = $3",
                &[
                    &SEALED_KINDS.to_vec(),
                    &consent.client_id.as_str(),
                    &consent.subject.to_string(),
                ],
            )
            .await?;
        }
        self.client()
            .await?
            .execute(
                "DELETE FROM oauth_record WHERE kind = 'consent' AND key = $1",
                &[&consent_id],
            )
            .await
            .map_err(db_err)?;
        Ok(count)
    }

    async fn sweep_expired(&self, now: std::time::SystemTime) -> Result<u64, StorageError> {
        let count = self.inner.sweep_expired(now).await?;
        self.client()
            .await?
            .execute(
                "DELETE FROM oauth_record WHERE kind = ANY($1) AND expires_at IS NOT NULL AND expires_at < $2",
                &[&SEALED_KINDS.to_vec(), &chrono::DateTime::<chrono::Utc>::from(now)],
            )
            .await
            .map_err(db_err)?;
        Ok(count)
    }
}
