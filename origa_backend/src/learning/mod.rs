//! Learning data of one user, read and written through the TrailBase row.
//!
//! The backend is a third writer next to the user's devices. TrailBase has
//! no conditional write (slice 0 probe), so an update is: fetch the row,
//! mutate it in the domain, read the stamp once more right before the
//! write, write the whole row with a fresh `updated_at`, then read the
//! stamp back. A stamp that moved before our write means another writer
//! landed since our read: the mutation runs again on the fresh row (the
//! client's change is preserved). A stamp that moved after our write means
//! a writer landed on top of ours: again a retry. At most `MAX_ATTEMPTS`
//! times. Residual window, named honestly: a client push that lands
//! between the second stamp read and our PATCH is overwritten (a few
//! milliseconds); the client merges the remote row before its own push,
//! so the reverse direction (we overwrite a read the client already made)
//! is covered by its merge.

use crate::sessions::{ServiceSessions, SessionError};
use crate::trailbase::TrailBase;
use crate::trailbase::records::{RecordError, Records};
use origa::domain::{OrigaError, User};
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

/// Attempts before the caller gets `Conflict`.
pub const MAX_ATTEMPTS: usize = 3;

#[derive(Debug, thiserror::Error)]
pub enum LearningError {
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error("the learning data changed during the update, retry")]
    Conflict,
    #[error("the user has no learning data yet")]
    NoData,
    #[error("the change is not valid: {0}")]
    Domain(String),
}

/// One lock per TrailBase user: two bot calls for the same user serialize.
#[derive(Default)]
pub struct KeyedLocks {
    inner: StdMutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl KeyedLocks {
    fn lock_for(&self, key: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    /// Drops the locks nobody holds any more, so the map follows the set of
    /// users active in this process instead of growing with every user ever
    /// seen. Locks are taken and released under the same std mutex guard of
    /// the map only for the clone; a held tokio guard keeps its Arc alive
    /// through the strong count, so dropping the map entry is safe.
    fn prune(&self) {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, lock| Arc::strong_count(lock) > 1);
    }
}

#[derive(Clone)]
pub struct LearningStore {
    trailbase: Arc<TrailBase>,
    sessions: ServiceSessions,
    locks: Arc<KeyedLocks>,
}

impl std::fmt::Debug for LearningStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LearningStore")
    }
}

/// A row as read: the user plus the stamp the data was current at.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub record_id: i64,
    /// The `updated_at` TrailBase holds for the row, RFC3339.
    pub snapshot_at: String,
    pub user: User,
}

impl LearningStore {
    pub fn new(trailbase: TrailBase, sessions: ServiceSessions) -> Self {
        Self {
            trailbase: Arc::new(trailbase),
            sessions,
            locks: Arc::default(),
        }
    }

    /// Reads the user's learning data.
    pub async fn read(&self, trailbase_id: &str) -> Result<Snapshot, LearningError> {
        self.locks.prune();
        let lock = self.locks.lock_for(trailbase_id);
        let _guard = lock.lock().await;
        self.fetch(trailbase_id).await
    }

    /// Makes sure the user has a learning row. An account born inside the
    /// chat connection (MCP-3165-1) has none until the first call: it is
    /// created here the way the app creates it on its first sync, with the
    /// language of the request as the native language.
    pub async fn ensure(
        &self,
        trailbase_id: &str,
        native_language: origa::domain::NativeLanguage,
    ) -> Result<(), LearningError> {
        self.locks.prune();
        let lock = self.locks.lock_for(trailbase_id);
        let _guard = lock.lock().await;
        let session = self.sessions.session().await?;
        let records = Records::new(&self.trailbase, &session.auth_token);
        match fetch(&records, trailbase_id).await {
            Ok(_) => return Ok(()),
            // Only a missing row is created; a transport or auth failure is
            // reported as it is.
            Err(LearningError::NoData) => {},
            Err(error) => return Err(error),
        }
        // The service session's claims name the service account, never
        // the user: a chat-born row starts with the placeholder email
        // until the app itself syncs (its first sync rewrites the row).
        let email = format!("{trailbase_id}@origa.invalid");
        let user = User::new(email, native_language, None);
        tracing::info!(
            event = "learning.row_created",
            "first learning row of a chat account"
        );
        records
            .create(&user, trailbase_id)
            .await
            .map_err(LearningError::Record)
    }

    /// Applies one change to the user's learning data and writes it back.
    pub async fn update<T, F>(&self, trailbase_id: &str, change: F) -> Result<T, LearningError>
    where
        F: Fn(&mut User) -> Result<T, OrigaError>,
    {
        self.locks.prune();
        let lock = self.locks.lock_for(trailbase_id);
        let _guard = lock.lock().await;
        for _ in 0..MAX_ATTEMPTS {
            let session = self.sessions.session().await?;
            let records = Records::new(&self.trailbase, &session.auth_token);
            let before = fetch(&records, trailbase_id).await?;
            let mut user = before.user.clone();
            let outcome = change(&mut user).map_err(|e| LearningError::Domain(e.to_string()))?;
            // Second read right before the write: a writer that landed while
            // we were mutating must not be overwritten.
            let latest = fetch(&records, trailbase_id).await?;
            if latest.snapshot_at != before.snapshot_at {
                tracing::warn!(
                    event = "learning.update_retry",
                    "row moved before the write"
                );
                continue;
            }
            let written = records
                .update(before.record_id, &user, trailbase_id)
                .await?;
            let landed = records
                .fetch(trailbase_id)
                .await?
                .is_some_and(|row| row.updated_at == written);
            if landed {
                return Ok(outcome);
            }
            tracing::warn!(
                event = "learning.update_retry",
                "another writer landed first"
            );
        }
        Err(LearningError::Conflict)
    }

    async fn fetch(&self, trailbase_id: &str) -> Result<Snapshot, LearningError> {
        let session = self.sessions.session().await?;
        let records = Records::new(&self.trailbase, &session.auth_token);
        fetch(&records, trailbase_id).await
    }
}

async fn fetch(records: &Records<'_>, trailbase_id: &str) -> Result<Snapshot, LearningError> {
    let row = records
        .fetch(trailbase_id)
        .await?
        .ok_or(LearningError::NoData)?;
    Ok(Snapshot {
        record_id: row.record_id,
        snapshot_at: row.updated_at,
        user: row.user,
    })
}
