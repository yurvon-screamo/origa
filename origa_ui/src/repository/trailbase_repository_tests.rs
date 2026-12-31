use super::*;
use origa::domain::{Card, NativeLanguage, PhraseCard, RateMode, Rating, RatingContext};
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
        path.contains("filter[updated_at][$ne]=2026-09-20T10%3A00%3A00%2B00%3A00"),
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
