use super::session::{TrailBaseSession, get_session, set_session_async};
use super::trailbase_client::{AuthError, TrailBaseClient};
use super::trailbase_id::uuid_to_ulid;
use chrono::{DateTime, Utc};
use origa::domain::{DailyLoad, KnowledgeSet, NativeLanguage, OrigaError, User};
use origa::traits::UserRepository;
use std::collections::HashSet;
use std::future::Future;
use ulid::Ulid;

use super::wire_fingerprint::wire_row_fingerprint;
use origa::domain::knowledge_set_codec;

#[cfg(test)]
#[path = "trailbase_repository_tests.rs"]
mod tests;

#[derive(Clone)]
pub struct TrailBaseUserRepository {
    client: TrailBaseClient,
    table_name: String,
}

/// A fetched remote row in its cheap form: the wire fields stay
/// undecoded (`knowledge_set` remains a raw string), and the content
/// fingerprint is computed before any materialization, so the sync
/// short-circuit (ADR-045) can skip without paying the multi-megabyte
/// inflate+parse of a large knowledge set.
pub(crate) struct RemoteRow {
    pub record_id: i64,
    pub fingerprint: String,
    /// Lightweight copy of the fetched row (every column except the fat
    /// string blobs) kept for the post-push fingerprint reconstruction:
    /// columns the client does not push survive into the server's row via
    /// PATCH-partial semantics, so the reconstruction base must remember
    /// them. ~1 KB instead of the megabyte-scale full row.
    pub wire_skeleton: serde_json::Value,
    row: UserRow,
}

impl RemoteRow {
    /// Decodes the row into a `User`. The nil-identity guard lives here so
    /// every consumer of a materialized remote user (sync, login) inherits
    /// it: a row whose `trailbase_id` does not decode to a real ULID would
    /// poison the local identity through `User::merge`.
    pub(crate) fn into_user(self) -> Result<User, OrigaError> {
        let user = self.row.to_user();
        if user.id() == Ulid::nil() {
            return Err(OrigaError::RepositoryError {
                reason: "Remote user trailbase_id did not decode to a valid ULID; refusing to sync a nil identity".to_string(),
            });
        }
        Ok(user)
    }

    /// The row's `updated_at` as the server stores it (RFC3339). Feeds the
    /// delta-probe bookkeeping — the probe compares against exactly this
    /// rendering, and every push writes the same renderer's output (see
    /// `user_to_json`), so the probe's equality comparison is consistent
    /// across the fleet.
    pub(crate) fn updated_at_rfc3339(&self) -> String {
        self.row.updated_at.to_rfc3339()
    }
}

/// Columns whose values dominate the row size (hundreds of KB to MB as
/// JSON strings) and are FULLY overwritten by every push — the
/// [`RemoteRow::wire_skeleton`] drops them because the pushed payload
/// always re-supplies their final values.
const SKELETON_DROPPED_COLUMNS: [&str; 3] = ["knowledge_set", "jlpt_progress", "imported_sets"];

/// Builds a [`RemoteRow`] from a raw wire row. A row without a numeric
/// record id is an explicit error — silently skipping it would make the
/// sync fall through to `create` and duplicate the row (ADR-045).
pub(crate) fn remote_row_from_value(row: serde_json::Value) -> Result<RemoteRow, OrigaError> {
    let Some(record_id) = row.get("id").and_then(serde_json::Value::as_i64) else {
        return Err(OrigaError::RepositoryError {
            reason: "Record ID missing from database row".to_string(),
        });
    };

    let fingerprint = wire_row_fingerprint(&row);
    let wire_skeleton = skeleton_from_value(&row);
    let parsed: UserRow = serde_json::from_value(row).map_err(|e| OrigaError::RepositoryError {
        reason: format!("Failed to parse remote user row: {e}"),
    })?;

    Ok(RemoteRow {
        record_id,
        fingerprint,
        wire_skeleton,
        row: parsed,
    })
}

/// Copies the row minus the fat blob columns (see
/// [`SKELETON_DROPPED_COLUMNS`]). A non-object row yields an empty
/// object — the fingerprint hash treats both shapes deterministically.
fn skeleton_from_value(row: &serde_json::Value) -> serde_json::Value {
    let serde_json::Value::Object(map) = row else {
        return serde_json::json!({});
    };
    serde_json::Value::Object(
        map.iter()
            .filter(|(key, _)| !SKELETON_DROPPED_COLUMNS.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    )
}

/// The result of a landed remote write: the record the server actually
/// holds afterwards (the id can differ from the requested one — the
/// update path re-resolves, the failure path falls through to `create`)
/// plus the exact wire payload that was pushed. The post-push sync
/// bookkeeping (fingerprint + probe stamp) is derived from this payload
/// instead of a full re-fetch (ADR-060).
pub(crate) struct SavedWireRow {
    pub record_id: i64,
    pub wire: serde_json::Value,
}

/// The remote half of the sync orchestration (ADR-045). Split from
/// [`UserRepository`] so the orchestration can be tested against an
/// in-memory spy and so raw-row access (no decode) is first-class.
pub(crate) trait RemoteUserSource {
    fn find_current_raw(&self) -> impl Future<Output = Result<Option<RemoteRow>, OrigaError>>;

    /// Pushes the user, returning the actual record id and the wire
    /// payload that landed (see [`SavedWireRow`]).
    fn save_with_record_id(
        &self,
        record_id: i64,
        user: &User,
    ) -> impl Future<Output = Result<SavedWireRow, OrigaError>>;

    fn create(&self, user: &User) -> impl Future<Output = Result<SavedWireRow, OrigaError>>;

    /// The delta probe: re-fetches the exact row `record_id` only when its
    /// `updated_at` differs from `seen_updated_at`. The stamp is written
    /// by the pushing device's own clock, so another device's change may
    /// carry a stamp on either side of the seen one: the comparison is
    /// inequality, not "newer". `Ok(None)` — unchanged
    /// (the common steady state, ~20 bytes of wire). `Ok(Some(row))` — the
    /// row itself, ready for the merge path (no second fetch needed).
    /// Auth errors map like every other sync request so `SessionExpired`
    /// reaches the retry filter.
    fn fetch_if_changed(
        &self,
        record_id: i64,
        seen_updated_at: &str,
    ) -> impl Future<Output = Result<Option<RemoteRow>, OrigaError>>;
}

fn map_auth_error(e: AuthError) -> OrigaError {
    match e {
        AuthError::SessionExpired => OrigaError::SessionExpired,
        // Never produced by the sync endpoints themselves (the variant is
        // only returned by the login endpoint); mapped explicitly so a
        // future producer cannot silently degrade into a generic message.
        AuthError::InvalidCredentials => OrigaError::RepositoryError {
            reason: "Server rejected the stored credentials".to_string(),
        },
        AuthError::NetworkError(msg) => OrigaError::RepositoryError {
            reason: format!("Network error: {}", msg),
        },
        AuthError::ServerError(msg) => OrigaError::RepositoryError {
            reason: format!("Server error: {}", msg),
        },
        AuthError::ApiError(msg) => OrigaError::RepositoryError {
            reason: format!("API error: {}", msg),
        },
    }
}

impl TrailBaseUserRepository {
    pub fn new() -> Self {
        Self {
            // The raised idle budget is what keeps slow-but-healthy
            // multi-MB sync pushes alive (rationale: SYNC_IDLE_TIMEOUT_MS).
            // Auth/login client instances keep the default.
            client: TrailBaseClient::new()
                .with_idle_timeout_ms(crate::utils::net_timeout::SYNC_IDLE_TIMEOUT_MS),
            table_name: "domain_user".to_string(),
        }
    }

    fn require_session(&self) -> Result<TrailBaseSession, OrigaError> {
        let session = get_session().ok_or_else(|| OrigaError::RepositoryError {
            reason: "Not authenticated".to_string(),
        })?;

        if session.email.is_empty() {
            return Err(OrigaError::RepositoryError {
                reason: "Email not found in session. Please re-login.".to_string(),
            });
        }

        Ok(session)
    }

    /// Fetches the current user's remote row without decoding it: the
    /// fingerprint covers every server column except `updated_at`
    /// (see `wire_fingerprint`). Duplicate rows (same email, legacy
    /// create-races) resolve to the smallest record id so the choice is
    /// deterministic across syncs.
    pub(crate) async fn find_current_raw(&self) -> Result<Option<RemoteRow>, OrigaError> {
        let session = self.require_session()?;

        let api = self.client.records(&self.table_name);
        let rows: Vec<serde_json::Value> = api
            .list_filtered("email", &session.email)
            .await
            .map_err(map_auth_error)?;

        let mut selected: Option<(i64, serde_json::Value)> = None;
        for row in rows {
            // A row without a numeric id is a broken server response: error
            // out instead of skipping — a skip would make the caller fall
            // through to `create` and duplicate the row (ADR-045).
            let Some(id) = row.get("id").and_then(serde_json::Value::as_i64) else {
                return Err(OrigaError::RepositoryError {
                    reason: "Record ID missing from database row".to_string(),
                });
            };
            let replaces_selection = match selected.as_ref() {
                None => true,
                Some((min_id, _)) => id < *min_id,
            };
            if replaces_selection {
                selected = Some((id, row));
            }
        }

        match selected {
            Some((_, row)) => remote_row_from_value(row).map(Some),
            None => Ok(None),
        }
    }

    pub async fn find_current(&self) -> Result<Option<(User, i64)>, OrigaError> {
        match self.find_current_raw().await? {
            Some(raw) => {
                let record_id = raw.record_id;
                Ok(Some((raw.into_user()?, record_id)))
            },
            None => Ok(None),
        }
    }

    /// Resolves the target row and pushes, reporting what actually landed
    /// (the record id + the pushed wire payload) so the caller can record
    /// the sync bookkeeping without a re-fetch (ADR-060). This is the
    /// reporting form of [`UserRepository::save`].
    pub(crate) async fn save_and_report(&self, user: &User) -> Result<SavedWireRow, OrigaError> {
        let session = self.require_session()?;

        // Fast path: the record id discovered by a previous sync or create
        // is cached in the session, so a save costs one PATCH — no lookup
        // fetch (ADR-045 1c).
        if let Some(record_id) = session.record_id {
            return self.save_with_record_id(record_id, user).await;
        }

        match self.find_current_raw().await? {
            // The session's record id was missing (legacy sessions predate
            // the cache): look the row up without decoding it and update.
            Some(raw) => self.save_with_record_id(raw.record_id, user).await,
            None => self.create(user).await,
        }
    }

    /// Builds the delta-probe path: the exact row, only when its stamp
    /// differs from the seen one (`$ne`, not `$gt`: the stamp comes from
    /// the pushing device's clock, and a device with a fast clock would
    /// otherwise never see a slower device's later edits).
    /// Percent-encoding matters — `+00:00` must travel as `%2B00%3A00`,
    /// otherwise the qs parser decodes the raw `+` into a space and the
    /// probe silently degrades to the safety valve.
    pub(crate) fn fetch_if_changed_path(
        table_name: &str,
        record_id: i64,
        seen_updated_at: &str,
    ) -> String {
        format!(
            "/api/records/v1/{}?filter[id][$eq]={}&filter[updated_at][$ne]={}&limit=1",
            table_name,
            urlencoding::encode(&record_id.to_string()),
            urlencoding::encode(seen_updated_at),
        )
    }

    /// The delta probe (ADR-045 Future work): one tiny filtered GET instead
    /// of the multi-megabyte row download on the skip path.
    pub(crate) async fn fetch_if_changed(
        &self,
        record_id: i64,
        seen_updated_at: &str,
    ) -> Result<Option<RemoteRow>, OrigaError> {
        let _session = self.require_session()?;

        let path = Self::fetch_if_changed_path(&self.table_name, record_id, seen_updated_at);
        let api = self.client.records(&self.table_name);
        let rows: Vec<serde_json::Value> = api.list_by_path(&path).await.map_err(map_auth_error)?;

        // The filters target the exact row; an empty answer means no
        // change. A row deleted server-side also answers empty — that
        // difference is detected by the periodic full check (the valve).
        // Cross-device clock skew is NOT a probe blind spot: the filter
        // is an inequality, a stamp that sorts either way answers.
        let Some(row) = rows.into_iter().next() else {
            return Ok(None);
        };
        remote_row_from_value(row).map(Some)
    }
}

impl Default for TrailBaseUserRepository {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(serde::Deserialize, serde::Serialize, Debug)]
struct UserRow {
    #[serde(default)]
    id: Option<i64>,
    trailbase_id: String,
    username: String,
    email: String,
    native_language: i32,
    jlpt_progress: Option<String>,
    current_japanese_level: Option<i32>,
    telegram_user_id: Option<i64>,
    knowledge_set: Option<String>,
    updated_at: DateTime<Utc>,
    imported_sets: Option<String>,
    #[serde(default)]
    daily_load: Option<i32>,
    #[serde(default)]
    known_vocab_hash: Option<i32>,
}

impl UserRow {
    fn to_user(&self) -> User {
        let ulid = uuid_to_ulid(&self.trailbase_id);

        let jlpt_progress = self
            .jlpt_progress
            .as_ref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();

        // knowledge_set is the only field that switches wire format
        // (plain JSON -> deflated). Its decode is recovering: a corrupt or
        // legacy value resolves to an empty KnowledgeSet so the existing
        // self-heal (merge no-op -> local overwrites remote) is preserved.
        let knowledge_set: KnowledgeSet = self
            .knowledge_set
            .as_deref()
            .map(knowledge_set_codec::decode)
            .unwrap_or_default();

        let imported_sets: HashSet<String> = self
            .imported_sets
            .as_ref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();

        User::from_row(
            ulid,
            self.email.clone(),
            self.username.clone(),
            jlpt_progress,
            NativeLanguage::from(self.native_language),
            self.telegram_user_id.map(|id| id as u64),
            knowledge_set,
            self.updated_at,
            imported_sets,
            match self.daily_load {
                Some(val) => DailyLoad::from(val),
                None => {
                    tracing::warn!(
                        "User daily_load is None, using default (Medium). DB migration may be needed."
                    );
                    DailyLoad::default()
                },
            },
            self.known_vocab_hash.unwrap_or(0) as u32,
        )
    }
}

pub(crate) fn user_to_json(
    user: &User,
    trailbase_id: &str,
) -> Result<serde_json::Value, OrigaError> {
    let jlpt_progress_json =
        serde_json::to_string(user.jlpt_progress()).map_err(|e| OrigaError::RepositoryError {
            reason: format!("jlpt_progress encode failed: {e}"),
        })?;
    let knowledge_set_wire = knowledge_set_codec::encode(user.knowledge_set())?;
    let imported_sets_json =
        serde_json::to_string(user.imported_sets()).map_err(|e| OrigaError::RepositoryError {
            reason: format!("imported_sets encode failed: {e}"),
        })?;

    Ok(serde_json::json!({
        "trailbase_id": trailbase_id,
        "username": user.username(),
        "email": user.email(),
        "native_language": i32::from(*user.native_language()),
        "current_japanese_level": i32::from(user.current_japanese_level()),
        "jlpt_progress": jlpt_progress_json,
        "telegram_user_id": user.telegram_user_id().copied().map(|id| id as i64),
        "knowledge_set": knowledge_set_wire,
        // Wire-bump: every push carries a fresh stamp — the delta probe's
        // invariant is "content changed ⟹ updated_at changed", and the
        // domain mutators (rate_card et al.) do NOT touch updated_at.
        // Pushing by definition means content changed, so the stamp is set
        // here, at the wire boundary, once for every mutator. The wire
        // fingerprint deliberately excludes this column (see
        // `wire_fingerprint`), so skip matching is unaffected.
        "updated_at": chrono::Utc::now().to_rfc3339(),
        "imported_sets": imported_sets_json,
        "daily_load": i32::from(*user.daily_load()),
        "known_vocab_hash": user.known_vocab_hash() as i32,
    }))
}

impl UserRepository for TrailBaseUserRepository {
    async fn get_current_user(&self) -> Result<Option<User>, OrigaError> {
        self.find_current()
            .await
            .map(|opt| opt.map(|(user, _)| user))
    }

    async fn save(&self, user: &User) -> Result<(), OrigaError> {
        self.save_and_report(user).await.map(|_| ())
    }

    async fn delete(&self, _user_id: Ulid) -> Result<(), OrigaError> {
        let _session = self.require_session()?;

        let api = self.client.records(&self.table_name);

        if let Some(raw) = self.find_current_raw().await? {
            api.delete(&raw.record_id.to_string())
                .await
                .map_err(map_auth_error)?;
        }

        Ok(())
    }
}

impl RemoteUserSource for TrailBaseUserRepository {
    async fn find_current_raw(&self) -> Result<Option<RemoteRow>, OrigaError> {
        TrailBaseUserRepository::find_current_raw(self).await
    }

    async fn fetch_if_changed(
        &self,
        record_id: i64,
        seen_updated_at: &str,
    ) -> Result<Option<RemoteRow>, OrigaError> {
        TrailBaseUserRepository::fetch_if_changed(self, record_id, seen_updated_at).await
    }

    async fn save_with_record_id(
        &self,
        record_id: i64,
        user: &User,
    ) -> Result<SavedWireRow, OrigaError> {
        let session = self.require_session()?;

        let api = self.client.records(&self.table_name);
        let body = user_to_json(user, &session.trailbase_id)?;

        match api.update(&record_id.to_string(), &body).await {
            Ok(()) => {
                // Self-heal legacy sessions: the id is now proven valid, so
                // later saves skip the lookup fetch entirely.
                if session.record_id != Some(record_id) {
                    let updated = TrailBaseSession {
                        record_id: Some(record_id),
                        ..session
                    };
                    set_session_async(&updated)
                        .await
                        .map_err(|e| OrigaError::RepositoryError {
                            reason: format!("Failed to update session: {e}"),
                        })?;
                }
                Ok(SavedWireRow {
                    record_id,
                    wire: body,
                })
            },
            // A failed update re-resolves the row: a live record (whatever
            // its id) retries the update and PROPAGATES on a second
            // failure — creating a duplicate row on a live record is never
            // right; only a genuinely missing row falls through to create
            // (ADR-045).
            Err(update_error) => {
                tracing::warn!(
                    "Record update by id {record_id} failed ({update_error:?}); re-resolving"
                );
                match self.find_current_raw().await? {
                    Some(raw) => {
                        api.update(&raw.record_id.to_string(), &body)
                            .await
                            .map_err(map_auth_error)?;
                        if session.record_id != Some(raw.record_id) {
                            let updated = TrailBaseSession {
                                record_id: Some(raw.record_id),
                                ..session
                            };
                            set_session_async(&updated).await.map_err(|e| {
                                OrigaError::RepositoryError {
                                    reason: format!("Failed to update session: {e}"),
                                }
                            })?;
                        }
                        Ok(SavedWireRow {
                            record_id: raw.record_id,
                            wire: body,
                        })
                    },
                    None => self.create(user).await,
                }
            },
        }
    }

    async fn create(&self, user: &User) -> Result<SavedWireRow, OrigaError> {
        let session = self.require_session()?;

        let api = self.client.records(&self.table_name);
        let body = user_to_json(user, &session.trailbase_id)?;

        let created_id = api.create(&body).await.map_err(map_auth_error)?;
        let record_id: i64 = created_id
            .parse()
            .map_err(|_| OrigaError::RepositoryError {
                reason: "Invalid record ID returned from create".to_string(),
            })?;

        let updated_session = TrailBaseSession {
            record_id: Some(record_id),
            ..session
        };
        set_session_async(&updated_session)
            .await
            .map_err(|e| OrigaError::RepositoryError {
                reason: format!("Failed to update session: {e}"),
            })?;

        Ok(SavedWireRow {
            record_id,
            wire: body,
        })
    }
}
