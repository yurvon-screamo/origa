//! Owned-branch dispatch and the one-shot install guard in a dedicated process.
//!
//! The duplicate-install check needs a slot already occupied by the owned
//! index, while the fallback target needs it empty. These incompatible
//! requirements live in separate processes: this target installs the index
//! and checks the owned lookups together with the duplicate error, in that
//! order.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::dictionary::pitch_audio::{
    ArchivedPitchAudioIndexBlob, PitchAudioIndex, access_pitch_index_blob, get_audio_entry_count,
    get_audio_for_reading, get_audio_for_word, init_pitch_audio_index,
    install_archived_pitch_index, is_pitch_audio_loaded, pitch_audio_version,
    serialize_pitch_index_blob_to_rkyv,
};
use origa::domain::OrigaError;

/// The v3 composite-key form exercises the full lookup fallback chain
/// ("word|reading" → "reading" → "word") through the global API.
fn index_v3_json() -> &'static str {
    r#"{"v":3,"total":5,"entries":{"役|やく":{"f":"yaku.opus","p":1},"役|えき":{"f":"eki.opus","p":0},"やく":{"f":"yaku_kana.opus","p":1},"えき":{"f":"eki_kana.opus","p":0},"役":{"f":"fallback.opus","p":0}}}"#
}

/// Stands in for an archived view: the install fails on the slot guard
/// before the reference is ever dereferenced.
fn dummy_archived_view() -> &'static ArchivedPitchAudioIndexBlob {
    let index =
        PitchAudioIndex::from_json(r#"{"v":1,"total":0,"entries":{}}"#).expect("valid index");
    let payload = serialize_pitch_index_blob_to_rkyv(&index.to_blob()).expect("serialize");
    access_pitch_index_blob(&payload).expect("access")
}

#[test]
fn init_installs_owned_branch_and_rejects_archived_duplicate() {
    // The slot is one-shot: install and the duplicate check share this
    // function so the second call always meets an occupied slot.

    // Act
    init_pitch_audio_index(index_v3_json()).expect("valid index installs");

    // Assert — every free function routes through the Owned branch.
    assert!(is_pitch_audio_loaded());
    assert_eq!(pitch_audio_version(), 3);
    assert_eq!(get_audio_entry_count(), 5);

    let composite = get_audio_for_word("役|やく").expect("composite key entry");
    assert_eq!(composite.file(), "yaku.opus");

    let by_reading = get_audio_for_reading("役", "やく").expect("composite fallback");
    assert_eq!(by_reading.file(), "yaku.opus");

    let kana_only = get_audio_for_reading("NoSuchWord", "えき").expect("reading fallback");
    assert_eq!(kana_only.file(), "eki_kana.opus");

    let word_only = get_audio_for_reading("役", "NoSuchReading").expect("word fallback");
    assert_eq!(word_only.file(), "fallback.opus");

    assert!(get_audio_for_word("NoSuchEntry").is_none());

    // Act + Assert — the occupied slot cannot take an archived view.
    let Err(OrigaError::PitchAudioParseError { reason }) =
        install_archived_pitch_index(dummy_archived_view())
    else {
        panic!("expected an already-initialized error");
    };
    assert!(reason.contains("already initialized"), "reason: {reason}");
}
