//! Fallback semantics of the pitch-audio global slot in a dedicated process.
//!
//! `PITCH_AUDIO_INDEX` is a one-shot `OnceLock` shared by the whole lib test
//! binary. Installing an index there makes the empty-slot lookups unreachable,
//! so this target owns a process where the slot is empty by construction and
//! the fallback assertions always execute.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::dictionary::pitch_audio::{
    get_audio_entry_count, get_audio_for_word, pitch_audio_version,
};

#[test]
fn lookups_before_initialization_yield_none_and_zero() {
    // Assert — no installation in this process; the slot stays empty.
    assert!(get_audio_for_word("猫").is_none());
    assert_eq!(pitch_audio_version(), 0);
    assert_eq!(get_audio_entry_count(), 0);
}
