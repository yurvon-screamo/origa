//! Owned-branch dispatch of the phrase index in a dedicated process.
//!
//! `PHRASE_INDEX` is a one-shot `OnceLock` shared by the whole lib test
//! binary, where two incompatible fixtures (8-phrase journeys, 15-phrase
//! lesson-builder) fight for the slot. The former `dispatch_tests` read
//! whichever fixture won and silently returned when the slot was empty —
//! green with zero assertions on an isolated run. This target owns its own
//! process and installs a small self-contained fixture itself, so both
//! tests always execute their assertions and a failed install is a panic,
//! not a skip.
//!
//! Unlike the pitch-audio recipe (#2000), the two checks can share one
//! binary: `init_phrase_index` is idempotent and race-tolerant (a loaded
//! slot short-circuits parsing, concurrent setters let the first win), so
//! a failed install cannot be masked by a parallel test.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::dictionary::phrase::{
    get_all_index_ids, get_chunk_id, get_index_entry, get_phrases_by_token, index_version,
    init_phrase_index, is_phrases_loaded, iter_index_entries, phrase_index_len,
};
use ulid::Ulid;

/// Self-contained fixture: three entries, known version/hash, a shared
/// `test` token (two hits) and a unique `morning` token (one hit).
const FIXTURE: &str = r#"{"v":7,"h":"phrase-dispatch-test","total":3,"phrases":[
    {"i":"01KPJ5S3N1DRFFD236Z4EZ03HJ","t":["test","hello"],"c":0},
    {"i":"01KPJ5S3N1DRFFD236Z4EZ03HK","t":["test","bye"],"c":1,"g":["01KJ9AVWBGC2BT0DMFPDYYFEWB"]},
    {"i":"01KPJ5S3N1DRFFD236Z4EZ03HN","t":["morning"],"c":2}
]}"#;

const HELLO_ID: &str = "01KPJ5S3N1DRFFD236Z4EZ03HJ";
const BYE_ID: &str = "01KPJ5S3N1DRFFD236Z4EZ03HK";
const MORNING_ID: &str = "01KPJ5S3N1DRFFD236Z4EZ03HN";
const UNKNOWN_ID: &str = "01KPJ5S3N1DRFFD236Z4EZ03ZZ";

fn install_fixture() {
    // A broken loader returns Err here and fails the test loud — no skip.
    init_phrase_index(FIXTURE).expect("valid self-owned fixture installs");
}

fn id(value: &str) -> Ulid {
    Ulid::from_string(value).expect("valid ULID")
}

#[test]
fn installed_index_accepts_reinit_without_parsing() {
    install_fixture();
    assert!(
        is_phrases_loaded(),
        "fixture installation left the phrase slot empty"
    );

    // Act + Assert — a loaded slot accepts any payload without parsing it,
    // and the reinit does not disturb the installed entries.
    assert!(
        init_phrase_index("not json").is_ok(),
        "loaded slot must accept garbage without parsing it"
    );
    assert_eq!(
        phrase_index_len(),
        3,
        "garbage reinit must not disturb the installed fixture"
    );
}

#[test]
fn installed_index_serves_every_dispatch_lookup() {
    install_fixture();
    assert!(
        is_phrases_loaded(),
        "fixture installation left the phrase slot empty"
    );

    // Assert — every free function routes through the Owned store and
    // reports the fixture's exact values, not just "something loaded".
    assert_eq!(phrase_index_len(), 3);
    assert_eq!(get_all_index_ids().len(), 3);
    assert_eq!(index_version(), (7, "phrase-dispatch-test".to_string()));
    assert_eq!(iter_index_entries().expect("loaded index").count(), 3);

    let hello_id = id(HELLO_ID);
    let hello = get_index_entry(&hello_id).expect("hello entry by id");
    assert_eq!(hello.id(), &hello_id);
    assert_eq!(hello.tokens().len(), 2);
    assert_eq!(hello.tokens()[0], "test");
    assert_eq!(hello.tokens()[1], "hello");
    assert_eq!(hello.chunk_id(), 0);
    assert_eq!(get_chunk_id(&hello_id), Some(0));

    let bye = get_index_entry(&id(BYE_ID)).expect("bye entry by id");
    assert_eq!(bye.chunk_id(), 1);
    assert_eq!(bye.grammar_rules().len(), 1);
    assert_eq!(bye.grammar_rules()[0], id("01KJ9AVWBGC2BT0DMFPDYYFEWB"));
    assert_eq!(get_chunk_id(&id(BYE_ID)), Some(1));

    let by_token = get_phrases_by_token("test");
    assert_eq!(by_token.len(), 2, "hello and bye both carry 'test'");
    assert!(by_token.iter().any(|e| e.id() == &hello_id));
    assert!(by_token.iter().any(|e| e.id() == &id(BYE_ID)));

    let morning = get_phrases_by_token("morning");
    assert_eq!(morning.len(), 1, "only morning carries 'morning'");
    assert_eq!(morning[0].id(), &id(MORNING_ID));
    assert_eq!(morning[0].chunk_id(), 2);

    assert!(
        get_index_entry(&id(UNKNOWN_ID)).is_none(),
        "an unindexed id must not resolve"
    );
}
