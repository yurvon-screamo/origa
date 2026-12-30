//! Whole-corpus contract between the runtime counter-audio key derivation
//! and the deployed v3 pin (uwuwu#2035, tester coverage).
//!
//! The unit vectors in `counters.rs` pin four bindings; the e2e pins cover
//! one suffix. Neither catches a derivation drift that only shows on other
//! bindings, nor a pin file whose keys no longer match what the runtime
//! emits (every clip would 404 and silently degrade to platform TTS). This
//! audit derives the v3 key for every binding of the shipped
//! `counters.json` through the public runtime function and compares the
//! full set with `tts/counter_audio_v3_sha256.json`, and pins the deployed
//! byte outcome of owner decision B (11.12.2026) as amended by uwuwu#3136:
//! 766 v2 clips preserved byte-identical under v3 keys, 74 regenerated,
//! minus the nine `棟` bindings re-read from the `ぼう` row to the `むね`
//! row in #3136 (eight of them were preserved, one regenerated; all nine
//! now carry newly generated clips): 758 preserved, 82 regenerated.
//!
//! Corpus policy follows ADR-098: skip locally without the corpus, hard
//! failure in CI where the artifact guarantees it.
//!
//! Run: `cargo test -p origa --test counter_audio_v3_pin_contract`.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use origa::dictionary::counters::counter_audio_path;
use sha2::{Digest, Sha256};
use ulid::Ulid;

fn counters_path() -> PathBuf {
    origa::corpus::cdn_dir()
        .join("counters")
        .join("counters.json")
}

fn pin_path(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../tts")
        .join(file)
}

fn pin_keys(file: &str) -> (HashSet<String>, HashSet<String>) {
    let text = fs::read_to_string(pin_path(file)).expect("pin file must be readable");
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("pin file must parse as JSON");
    let keys = value
        .get("keys")
        .and_then(serde_json::Value::as_object)
        .expect("pin file must carry a keys object");
    let audio_ids: HashSet<String> = keys.keys().cloned().collect();
    let shas: HashSet<String> = keys
        .values()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect();
    (audio_ids, shas)
}

fn pin_map(file: &str) -> HashMap<String, String> {
    let text = fs::read_to_string(pin_path(file)).expect("pin file must be readable");
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("pin file must parse as JSON");
    let keys = value
        .get("keys")
        .and_then(serde_json::Value::as_object)
        .expect("pin file must carry a keys object");
    keys.iter()
        .map(|(id, sha)| {
            (
                id.clone(),
                sha.as_str()
                    .expect("pin values must be sha256 hex strings")
                    .to_owned(),
            )
        })
        .collect()
}

/// The superseded v2 derivation, reproduced only to address the v2 pin
/// binding-by-binding; the runtime itself derives v3 exclusively.
fn v2_audio_id(suffix: &str, number: u8, reading: &str) -> String {
    let digest = Sha256::digest(format!("{suffix}|{number}|{reading}|v2"));
    let mut random = [0u8; 16];
    random[6..].copy_from_slice(&digest[..10]);
    let encoded = Ulid::from_parts(0, u128::from_be_bytes(random)).to_string();
    format!("{}TTS", &encoded[..23])
}

fn corpus_bindings() -> Option<Vec<(String, u8, String)>> {
    let path = counters_path();
    if !origa::corpus::corpus_available("counter_audio_v3_pin_contract", &path) {
        return None;
    }
    let text = fs::read_to_string(&path).expect("counters.json must be readable");
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("counters.json must parse as JSON");
    let counters = value
        .get("counters")
        .and_then(serde_json::Value::as_array)
        .expect("counters.json must carry a counters array");
    let mut bindings = Vec::new();
    for entry in counters {
        let suffix = entry
            .get("suffix")
            .and_then(serde_json::Value::as_str)
            .expect("counter entry must carry a suffix")
            .to_owned();
        for reading in entry
            .get("readings")
            .and_then(serde_json::Value::as_array)
            .expect("counter entry must carry readings")
        {
            let number = reading
                .get("number")
                .and_then(serde_json::Value::as_u64)
                .expect("reading must carry a number") as u8;
            let kana = reading
                .get("reading")
                .and_then(serde_json::Value::as_str)
                .expect("reading must carry its kana")
                .to_owned();
            bindings.push((suffix.clone(), number, kana));
        }
    }
    Some(bindings)
}

fn derived_audio_id(suffix: &str, number: u8, reading: &str) -> String {
    let path = counter_audio_path(suffix, number, reading);
    path.strip_prefix("counters/audio/")
        .and_then(|rest| rest.strip_suffix(".opus"))
        .expect("runtime path must be a counters/audio opus object")
        .to_owned()
}

#[test]
fn runtime_derivation_covers_every_binding_of_the_deployed_v3_pin() {
    // Arrange
    let Some(bindings) = corpus_bindings() else {
        return;
    };
    let (pinned_ids, _) = pin_keys("counter_audio_v3_sha256.json");

    // Act
    let derived: HashSet<String> = bindings
        .iter()
        .map(|(suffix, number, reading)| derived_audio_id(suffix, *number, reading))
        .collect();

    // Assert
    assert!(
        !bindings.is_empty(),
        "the shipped counters.json must not be empty"
    );
    assert_eq!(
        derived.len(),
        bindings.len(),
        "every corpus binding must derive a distinct audio id"
    );
    assert_eq!(
        derived, pinned_ids,
        "runtime v3 derivation must reproduce the deployed pin key-for-key; \
         a drift here 404s every immutable clip the pin does not cover"
    );
}

#[test]
fn deployed_v3_bytes_preserve_758_v2_clips_and_regenerate_82_after_mune_reread() {
    // Arrange
    let Some(bindings) = corpus_bindings() else {
        return;
    };
    let v2_pin = pin_map("counter_audio_v2_sha256.json");
    let v3_pin = pin_map("counter_audio_v3_sha256.json");

    // Act: compare bytes per binding, not as corpus-wide sha sets, so a
    // permutation of clips inside the pin cannot masquerade as preservation.
    let mut preserved = 0usize;
    let mut regenerated = 0usize;
    for (suffix, number, reading) in &bindings {
        let v2_id = v2_audio_id(suffix, *number, reading);
        let v3_id = derived_audio_id(suffix, *number, reading);
        let v2_sha = v2_pin
            .get(&v2_id)
            .expect("every binding must be present in the v2 pin");
        let v3_sha = v3_pin
            .get(&v3_id)
            .expect("every binding must be present in the v3 pin");
        if v2_sha == v3_sha {
            preserved += 1;
        } else {
            regenerated += 1;
        }
    }

    // Assert
    assert_eq!(bindings.len(), 840, "the corpus must carry 840 bindings");
    assert_eq!(v3_pin.len(), 840, "the v3 pin must cover the whole corpus");
    assert_eq!(
        preserved, 758,
        "owner decision B (766) minus the eight preserved 棟 bindings re-read in uwuwu#3136"
    );
    assert_eq!(
        regenerated, 82,
        "owner decision B risk group (74) plus the nine re-read 棟 bindings of uwuwu#3136, \
         minus the one of them that was already in the risk group"
    );
}
