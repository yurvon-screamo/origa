use super::*;
use origa::domain::{Card, PhraseCard, RateMode, Rating, RatingContext};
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
    let body = user_to_json(&user, "00000000-0000-0000-0000-000000000001").expect("user_to_json");
    let row: UserRow = serde_json::from_value(body).expect("UserRow deserialize from wire body");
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
    body["knowledge_set"] = serde_json::Value::String("DEFLATE;!!!corrupt-base64!!!".to_string());

    // Act
    let row: UserRow = serde_json::from_value(body).expect("UserRow deserialize from wire body");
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
    use origa::domain::{ONBOARDING_COMPLETED_KEY, ONBOARDING_SKIPPED_KEY};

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
    let body = user_to_json(&user, "00000000-0000-0000-0000-000000000003").expect("user_to_json");
    let row: UserRow = serde_json::from_value(body).expect("UserRow deserialize from wire body");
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
    let row: UserRow = serde_json::from_value(body).expect("UserRow deserialize from wire body");
    let restored = row.to_user();
    assert!(
        restored.is_set_imported(ONBOARDING_COMPLETED_KEY),
        "ONBOARDING_COMPLETED_KEY must survive the wire round-trip"
    );
    assert!(restored.is_onboarding_completed());
}

#[test]
fn sync_repository_client_carries_the_sync_idle_budget() {
    // Arrange / Act — the repository owns its own transport instance; the
    // auth clients are built elsewhere and carry AUTH_IDLE_TIMEOUT_MS.
    let repo = TrailBaseUserRepository::new();

    // Assert — the sync path's multi-megabyte PATCH upload gets the raised
    // budget (SYNC_IDLE_TIMEOUT_MS), not the 10 s network default and not
    // the 60 s auth budget.
    assert_eq!(
        repo.client.idle_timeout_ms(),
        crate::utils::net_timeout::SYNC_IDLE_TIMEOUT_MS
    );
}

#[test]
fn probe_path_targets_the_exact_row_with_percent_encoded_stamp() {
    // The `+00:00` timezone suffix MUST travel percent-encoded: the qs
    // parser turns a raw `+` into a space, the server would compare
    // against a mangled stamp, and the probe would silently degrade to
    // the safety valve (a false alarm every single sync).
    let path = TrailBaseUserRepository::fetch_if_changed_path(
        "domain_user",
        7,
        "2026-09-20T10:00:00+00:00",
    );

    assert!(path.starts_with("/api/records/v1/domain_user?"));
    assert!(path.contains("filter[id][$eq]=7"));
    assert!(path.contains("limit=1"));
    assert!(
        path.contains("filter[updated_at][$gt]=2026-09-20T10%3A00%3A00%2B00%3A00"),
        "the stamp must be percent-encoded (+ → %2B, : → %3A), got: {path}"
    );
    assert!(
        !path.contains("+00:00"),
        "no raw plus may survive in the query string"
    );
}

#[test]
fn user_to_json_bumps_updated_at_on_the_wire() {
    // The delta probe's invariant: pushing means content changed, so the
    // wire stamp is always fresh — the domain mutators (rate_card et al.)
    // do not touch updated_at, the bump happens here, once, for all of
    // them.
    let user = fixture_user();

    let before = chrono::Utc::now();
    let body = user_to_json(&user, "00000000-0000-0000-0000-000000000005").expect("user_to_json");
    let after = chrono::Utc::now();
    let wire_stamp = body["updated_at"].as_str().expect("wire updated_at");
    let parsed = chrono::DateTime::parse_from_rfc3339(wire_stamp)
        .expect("RFC3339 stamp")
        .with_timezone(&chrono::Utc);

    // The wire stamp is the serialization instant: both bounds matter.
    // A past stamp breaks the delta probe's freshness contract, a future
    // stamp is not a real push moment. The old `now() - 5s` check caught
    // only staleness beyond five seconds — it missed a future stamp and
    // a stale-but-recent one.
    assert!(
        parsed >= before && parsed <= after,
        "the wire stamp must fall inside the serialization window [{before}, {after}], got: {wire_stamp}"
    );
}
