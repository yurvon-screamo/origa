//! Postgres-backed `oauth-as` storage.
//!
//! Semantics come from the library's `MemoryStorage`; this wrapper adds
//! write-through persistence for the two record kinds that must survive a
//! restart: client registrations and consents. Authorization codes,
//! tokens, refresh chains, PAR handles and replay ids live in memory for
//! the process lifetime (a restart asks chat bots to reconnect), recorded
//! here as an accepted deviation from the plan.

use crate::db::Db;
use oauth_as::device::DeviceGrantState;
use oauth_as::store::{MemoryStorage, Storage, StorageError};
use oauth_as::{
    AuthorizationCodeRecord, Client, ClientId, DeviceGrant, IssuedToken, RefreshTokenRecord,
    WriteOutcome,
};
use serde_json::Value;
use std::fmt;
use std::sync::Arc;

#[derive(Clone)]
pub struct PgStorage {
    pool: deadpool_postgres::Pool,
    inner: Arc<MemoryStorage>,
}

impl fmt::Debug for PgStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PgStorage")
    }
}

impl PgStorage {
    /// Opens the store and replays the persisted clients and consents.
    pub async fn open(db: &Db) -> Result<Self, StorageError> {
        let storage = Self {
            pool: db.pool().clone(),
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
        self.inner.put_authorization_code(record).await
    }
    async fn compare_and_swap_authorization_code(
        &self,
        expected: &oauth_as::authorization::AuthorizationCodeState,
        updated: AuthorizationCodeRecord,
    ) -> Result<bool, StorageError> {
        self.inner
            .compare_and_swap_authorization_code(expected, updated)
            .await
    }
    async fn take_authorization_code(
        &self,
        code: &str,
    ) -> Result<Option<AuthorizationCodeRecord>, StorageError> {
        self.inner.take_authorization_code(code).await
    }
    async fn put_pushed_authorization_request(
        &self,
        record: oauth_as::par::PushedAuthorizationRequest,
    ) -> Result<WriteOutcome, StorageError> {
        self.inner.put_pushed_authorization_request(record).await
    }
    async fn take_pushed_authorization_request(
        &self,
        request_uri: &str,
    ) -> Result<Option<oauth_as::par::PushedAuthorizationRequest>, StorageError> {
        self.inner
            .take_pushed_authorization_request(request_uri)
            .await
    }
    async fn put_token(&self, token: IssuedToken) -> Result<WriteOutcome, StorageError> {
        self.inner.put_token(token).await
    }
    async fn get_token(
        &self,
        access_token: &str,
    ) -> Result<Option<Arc<IssuedToken>>, StorageError> {
        self.inner.get_token(access_token).await
    }
    async fn delete_token(&self, access_token: &str) -> Result<(), StorageError> {
        self.inner.delete_token(access_token).await
    }
    async fn put_refresh_token(
        &self,
        record: RefreshTokenRecord,
    ) -> Result<WriteOutcome, StorageError> {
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
        self.inner
            .rotate_refresh_token(expected, spent, access, next)
            .await
    }
    async fn take_refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<Option<RefreshTokenRecord>, StorageError> {
        self.inner.take_refresh_token(refresh_token).await
    }

    async fn revoke_token_family(
        &self,
        family_id: &str,
        window: oauth_as::store::RevocationWindow,
    ) -> Result<u64, StorageError> {
        self.inner.revoke_token_family(family_id, window).await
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
        let count = self.inner.revoke_consent(consent_id, window).await?;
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
        self.inner.sweep_expired(now).await
    }
}
