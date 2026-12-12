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
//! byte outcome of owner decision B (11.12.2026): 766 v2 clips preserved
//! byte-identical under v3 keys, 74 regenerated.
//!
//! Corpus policy follows ADR-098: skip locally without the corpus, hard
//! failure in CI where the artifact guarantees it.
//!
//! Run: `cargo test -p origa --test counter_audio_v3_pin_contract`.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use origa::dictionary::counters::counter_audio_path;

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
fn deployed_v3_bytes_preserve_766_v2_clips_and_regenerate_74() {
    // Arrange
    let (_, v2_shas) = pin_keys("counter_audio_v2_sha256.json");
    let (v3_ids, v3_shas) = pin_keys("counter_audio_v3_sha256.json");

    // Act
    let preserved = v2_shas.intersection(&v3_shas).count();
    let regenerated = v3_shas.difference(&v2_shas).count();

    // Assert
    assert_eq!(v3_ids.len(), 840, "the v3 pin must cover the whole corpus");
    assert_eq!(v3_shas.len(), 840, "every v3 clip must have distinct bytes");
    assert_eq!(
        preserved, 766,
        "owner decision B: clips outside the risk group keep their v2 bytes"
    );
    assert_eq!(
        regenerated, 74,
        "owner decision B: the risk-group superset was regenerated under v3"
    );
}
