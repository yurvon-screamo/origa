//! Learning data of one user, read and written through the TrailBase row.
//!
//! The backend is a third writer next to the user's devices. TrailBase has
//! no conditional write (slice 0 probe), so an update is: fetch the row,
//! mutate it in the domain, write it with a fresh `updated_at`, then read
//! the stamp back. Another writer that landed in between leaves its own
//! stamp, and the mutation runs again on the fresh row, at most
//! `MAX_ATTEMPTS` times. The client merges the remote row before every
//! push, so its writes do not clobber ours unless its read predates our
//! write; that window is the accepted residual risk of this design.

use crate::sessions::{SessionError, SessionStore};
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
            .expect("the lock map is never poisoned: guards only clone Arcs")
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }
}

#[derive(Clone)]
pub struct LearningStore {
    trailbase: Arc<TrailBase>,
    sessions: SessionStore,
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
    pub fn new(trailbase: TrailBase, sessions: SessionStore) -> Self {
        Self {
            trailbase: Arc::new(trailbase),
            sessions,
            locks: Arc::default(),
        }
    }

    /// Reads the user's learning data.
    pub async fn read(&self, trailbase_id: &str) -> Result<Snapshot, LearningError> {
        let lock = self.locks.lock_for(trailbase_id);
        let _guard = lock.lock().await;
        self.fetch(trailbase_id).await
    }

    /// Applies one change to the user's learning data and writes it back.
    pub async fn update<T, F>(&self, trailbase_id: &str, change: F) -> Result<T, LearningError>
    where
        F: Fn(&mut User) -> Result<T, OrigaError>,
    {
        let lock = self.locks.lock_for(trailbase_id);
        let _guard = lock.lock().await;
        for _ in 0..MAX_ATTEMPTS {
            let session = self.sessions.load(trailbase_id).await?;
            let records = Records::new(&self.trailbase, &session.auth_token);
            let before = fetch(&records, trailbase_id).await?;
            let mut user = before.user.clone();
            let outcome = change(&mut user).map_err(|e| LearningError::Domain(e.to_string()))?;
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
        let session = self.sessions.load(trailbase_id).await?;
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
