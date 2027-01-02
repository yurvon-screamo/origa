//! Wire shape of the TrailBase `user` row and the TrailBase user id.
//!
//! Shared by the client (`origa_ui`) and the backend service
//! (`origa_backend`, task origa#3165): both encode and decode the same row,
//! so the mapping lives once in the domain crate.

//! Conversion between the TrailBase user id (JWT `sub`) and the `Ulid` used
//! throughout the app as the canonical user identity.
//!
//! TrailBase encodes the user UUID as url-safe base64, but to stay robust across
//! server/auth-provider changes this module accepts three encodings in order:
//! url-safe base64 without padding, url-safe base64 with padding, and a
//! canonical hex UUID with dashes. Any input that does not decode to exactly
//! 16 bytes fails safe to `Ulid::nil()` and emits a warning so callers can guard
//! against the nil value (nil is the bug state, not a valid identity).

use super::knowledge_set_codec;
use super::{DailyLoad, KnowledgeSet, NativeLanguage, OrigaError, User};
use chrono::{DateTime, Utc};
use std::collections::HashSet;

use base64::Engine;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use ulid::Ulid;

/// Decode a TrailBase user id from a JWT `sub` claim into a `Ulid`.
///
/// Order tried: url-safe base64 no-pad, url-safe base64 padded, hex UUID with
/// dashes. Returns `Ulid::nil()` (and warns) when no encoding yields 16 bytes;
/// callers must treat nil as "unknown identity" and avoid propagating it.
pub fn uuid_to_ulid(b64_uuid: &str) -> Ulid {
    if b64_uuid.is_empty() {
        tracing::warn!("Empty trailbase_id, using nil ULID");
        return Ulid::nil();
    }

    if let Some(ulid) = decode_base64_to_ulid(&URL_SAFE_NO_PAD, b64_uuid) {
        return ulid;
    }
    if let Some(ulid) = decode_base64_to_ulid(&URL_SAFE, b64_uuid) {
        return ulid;
    }
    if let Some(ulid) = decode_hex_uuid_to_ulid(b64_uuid) {
        return ulid;
    }

    tracing::warn!(
        "Invalid trailbase_id format (expected 16-byte base64 or hex UUID), using nil ULID: {}",
        redact(b64_uuid)
    );
    Ulid::nil()
}

/// Pure projection of a session's `trailbase_id` onto the canonical `Ulid`:
/// empty and undecodable ids resolve to `None` — nil is the bug state, not a
/// valid identity. Shared by the legacy nil-row migration and the
/// session-scoped `get_current_user` read.
pub fn canonical_id_from_trailbase_id(trailbase_id: &str) -> Option<Ulid> {
    if trailbase_id.is_empty() {
        return None;
    }
    let id = uuid_to_ulid(trailbase_id);
    (id != Ulid::nil()).then_some(id)
}

fn decode_base64_to_ulid(engine: &impl Engine, input: &str) -> Option<Ulid> {
    let bytes = engine.decode(input).ok()?;
    bytes_to_ulid(&bytes)
}

fn decode_hex_uuid_to_ulid(input: &str) -> Option<Ulid> {
    let stripped = input.replace('-', "");
    if stripped.len() != 32 {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (i, chunk) in stripped.as_bytes().chunks(2).enumerate() {
        let hex = std::str::from_utf8(chunk).ok()?;
        bytes[i] = u8::from_str_radix(hex, 16).ok()?;
    }
    Some(Ulid::from_bytes(bytes))
}

fn bytes_to_ulid(bytes: &[u8]) -> Option<Ulid> {
    if bytes.len() != 16 {
        return None;
    }
    let mut arr = [0u8; 16];
    arr.copy_from_slice(bytes);
    Some(Ulid::from_bytes(arr))
}

/// Reduce an identifier before logging so full user ids do not land in logs.
pub fn redact(id: &str) -> String {
    let len = id.chars().count();
    if len <= 8 {
        return "***".to_string();
    }
    let first: String = id.chars().take(4).collect();
    let last: String = id.chars().skip(len.saturating_sub(4)).collect();
    format!("{first}…{last} ({len} chars)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    fn encode_ulid_as_base64_url_no_pad(ulid: Ulid) -> String {
        URL_SAFE_NO_PAD.encode(ulid.to_bytes())
    }

    fn encode_ulid_as_base64_url_padded(ulid: Ulid) -> String {
        URL_SAFE.encode(ulid.to_bytes())
    }

    fn encode_ulid_as_hex_uuid(ulid: Ulid) -> String {
        let bytes = ulid.to_bytes();
        // Format as 8-4-4-4-12 canonical UUID with dashes.
        format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            bytes[0],
            bytes[1],
            bytes[2],
            bytes[3],
            bytes[4],
            bytes[5],
            bytes[6],
            bytes[7],
            bytes[8],
            bytes[9],
            bytes[10],
            bytes[11],
            bytes[12],
            bytes[13],
            bytes[14],
            bytes[15]
        )
    }

    const KNOWN_BYTES: [u8; 16] = [
        0x01, 0x67, 0x4f, 0x3a, 0x4e, 0x32, 0xdf, 0x41, 0x8c, 0x6b, 0x27, 0x4e, 0x73, 0x91, 0x5f,
        0xce,
    ];

    #[test]
    fn uuid_to_ulid_decodes_base64_url_no_pad_correctly() {
        let expected = Ulid::from_bytes(KNOWN_BYTES);
        let b64 = encode_ulid_as_base64_url_no_pad(expected);

        let decoded = uuid_to_ulid(&b64);

        assert_eq!(decoded, expected);
    }

    #[test]
    fn uuid_to_ulid_decodes_base64_url_padded_correctly() {
        let expected = Ulid::from_bytes(KNOWN_BYTES);
        let b64 = encode_ulid_as_base64_url_padded(expected);

        let decoded = uuid_to_ulid(&b64);

        assert_eq!(decoded, expected);
    }

    #[test]
    fn uuid_to_ulid_decodes_hex_uuid_with_dashes_correctly() {
        let expected = Ulid::from_bytes(KNOWN_BYTES);
        let hex = encode_ulid_as_hex_uuid(expected);

        let decoded = uuid_to_ulid(&hex);

        assert_eq!(decoded, expected);
    }

    #[test]
    fn uuid_to_ulid_roundtrip_for_random_ulid() {
        let original = Ulid::new();
        let b64 = encode_ulid_as_base64_url_no_pad(original);

        let decoded = uuid_to_ulid(&b64);

        assert_eq!(decoded, original);
    }

    #[test]
    fn uuid_to_ulid_returns_nil_for_invalid_input() {
        assert_eq!(uuid_to_ulid("not-a-valid-base64-uuid"), Ulid::nil());
    }

    #[test]
    fn uuid_to_ulid_returns_nil_for_empty_input() {
        assert_eq!(uuid_to_ulid(""), Ulid::nil());
    }

    #[test]
    fn uuid_to_ulid_returns_nil_for_truncated_base64() {
        assert_eq!(uuid_to_ulid("AQEBAQEBAQE"), Ulid::nil());
    }

    #[test]
    fn uuid_to_ulid_returns_nil_for_hex_wrong_length() {
        assert_eq!(uuid_to_ulid("550e8400-e29b-41d4"), Ulid::nil());
    }

    #[test]
    fn canonical_id_returns_none_for_empty_trailbase_id() {
        // No session id means we cannot derive a canonical id; deferring the
        // migration (rather than guessing) is the correct outcome.
        assert!(canonical_id_from_trailbase_id("").is_none());
    }

    #[test]
    fn canonical_id_returns_none_for_undecodable_trailbase_id() {
        // uuid_to_ulid fails safe to nil for garbage input; the canonical-id
        // resolver must treat nil as "no id" and return None so callers defer
        // instead of keying records under nil again.
        assert!(canonical_id_from_trailbase_id("not-a-valid-id").is_none());
    }

    #[test]
    fn canonical_id_returns_some_for_valid_base64_url_no_pad() {
        let expected = Ulid::from_bytes(KNOWN_BYTES);
        let encoded = URL_SAFE_NO_PAD.encode(expected.to_bytes());

        let resolved = canonical_id_from_trailbase_id(&encoded);

        assert_eq!(resolved, Some(expected));
    }

    #[test]
    fn canonical_id_returns_some_for_valid_hex_uuid() {
        let expected = Ulid::from_bytes(KNOWN_BYTES);
        let hex = encode_ulid_as_hex_uuid(expected);

        let resolved = canonical_id_from_trailbase_id(&hex);

        assert_eq!(resolved, Some(expected));
    }

    #[test]
    fn redact_hides_middle_of_long_id() {
        let redacted = redact("abcdefgh1234567890");
        assert!(redacted.contains('…'));
        assert!(!redacted.contains("efgh1234"));
    }

    #[test]
    fn redact_masks_short_input() {
        assert_eq!(redact("abc"), "***");
    }
}

#[derive(serde::Deserialize, serde::Serialize, Debug)]
pub struct UserRow {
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
    /// The row's `updated_at` as the server stores it.
    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }

    pub fn to_user(&self) -> User {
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

pub fn user_to_json(user: &User, trailbase_id: &str) -> Result<serde_json::Value, OrigaError> {
    let jlpt_progress_json =
        serde_json::to_string(user.step_progress()).map_err(|e| OrigaError::RepositoryError {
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

#[cfg(test)]
mod roundtrip_tests {
    use super::*;
    use crate::domain::{Card, PhraseCard, RateMode, Rating, RatingContext};
    use ulid::Ulid;

    fn fixture_user() -> User {
        let mut user = User::new(
            "row-test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let study_card = user
            .create_card(Card::Phrase(PhraseCard::new(Ulid::new())))
            .expect("create_card");
        user.rate_card(
            *study_card.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .expect("rate_card");
        user
    }

    #[test]
    fn user_to_json_then_userrow_roundtrip_preserves_knowledge_set() {
        // Arrange
        let user = fixture_user();

        // Act — encode to the wire body, then deserialize back as a UserRow
        // (the shape TrailBase returns), and rebuild the User exactly as the
        // production read path does.
        let body =
            user_to_json(&user, "00000000-0000-0000-0000-000000000001").expect("user_to_json");
        let row: UserRow =
            serde_json::from_value(body).expect("UserRow deserialize from wire body");
        let restored = row.to_user();

        // Assert — the deflated wire format is lossless end-to-end: what the
        // write path produces, the read path reconstructs.
        assert_eq!(
            user.knowledge_set(),
            restored.knowledge_set(),
            "knowledge_set must survive the full encode -> wire -> decode roundtrip"
        );
        assert_eq!(user.email(), restored.email());
        assert_eq!(user.username(), restored.username());
    }

    #[test]
    fn userrow_to_user_self_heals_on_corrupt_knowledge_set() {
        // Arrange — a valid wire body, but the knowledge_set field is replaced
        // with an unparseable deflated payload. This models a corrupt remote
        // row (truncated write, bit flip in the BLOB, a partial column write).
        let user = fixture_user();
        let mut body =
            user_to_json(&user, "00000000-0000-0000-0000-000000000002").expect("user_to_json");
        body["knowledge_set"] =
            serde_json::Value::String("DEFLATE;!!!corrupt-base64!!!".to_string());

        // Act
        let row: UserRow =
            serde_json::from_value(body).expect("UserRow deserialize from wire body");
        let restored = row.to_user();

        // Assert — self-heal: the read path resolves a corrupt knowledge_set
        // to empty (not panic, not Err, not partial garbage). The subsequent
        // merge_current_user + save_local_and_sync_remote then overwrites the
        // corrupt remote with the device's local data — the device never
        // loses its own progress.
        assert_eq!(
            restored.knowledge_set(),
            &KnowledgeSet::default(),
            "corrupt knowledge_set must self-heal to empty, never panic"
        );
    }

    /// Regression guard for the cross-device onboarding-repeat bug: the
    /// `__onboarding_skipped__` / `__onboarding_completed__` sentinel keys
    /// live inside `imported_sets`, so they MUST survive the
    /// `user_to_json` → wire → `UserRow::to_user` round-trip. If they are
    /// dropped, a user who skips onboarding on device A is shown onboarding
    /// again on device B because `is_onboarding_completed()` returns false.
    #[test]
    fn user_to_json_then_userrow_roundtrip_preserves_onboarding_sentinels() {
        use crate::domain::{ONBOARDING_COMPLETED_KEY, ONBOARDING_SKIPPED_KEY};

        // Arrange — a user who skipped onboarding (skip path writes
        // ONBOARDING_SKIPPED_KEY via mark_set_as_imported).
        let mut user = User::new(
            "sentinel-test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        user.mark_set_as_imported(ONBOARDING_SKIPPED_KEY.to_string());
        assert!(
            user.is_onboarding_completed(),
            "fixture precondition: user must be onboarding-completed before round-trip"
        );

        // Act — encode to the wire body, deserialize back as a UserRow, rebuild.
        let body =
            user_to_json(&user, "00000000-0000-0000-0000-000000000003").expect("user_to_json");
        let row: UserRow =
            serde_json::from_value(body).expect("UserRow deserialize from wire body");
        let restored = row.to_user();

        // Assert — both sentinel keys survive, and the routing guard still
        // reports onboarding as completed after the round-trip.
        assert!(
            restored.is_set_imported(ONBOARDING_SKIPPED_KEY),
            "ONBOARDING_SKIPPED_KEY must survive the wire round-trip"
        );
        assert!(
            restored.is_onboarding_completed(),
            "is_onboarding_completed() must be true after the round-trip — \
             a false here is the cross-device onboarding-repeat regression"
        );

        // Also cover the completed-marker path (written by the finish path via
        // mark_onboarding_completed, which inserts ONBOARDING_COMPLETED_KEY).
        let mut finished = User::new(
            "completed-test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        finished.mark_onboarding_completed();
        let body =
            user_to_json(&finished, "00000000-0000-0000-0000-000000000004").expect("user_to_json");
        let row: UserRow =
            serde_json::from_value(body).expect("UserRow deserialize from wire body");
        let restored = row.to_user();
        assert!(
            restored.is_set_imported(ONBOARDING_COMPLETED_KEY),
            "ONBOARDING_COMPLETED_KEY must survive the wire round-trip"
        );
        assert!(restored.is_onboarding_completed());
    }
}
