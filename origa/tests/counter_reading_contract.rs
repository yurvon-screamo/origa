//! Reading rows of the shipped `counters/counters.json` that a dictionary
//! fixes for the whole series (uwuwu#3136).
//!
//! The counter card shows one reading row per suffix. A single wrong cell in
//! the row teaches a non-existent form: `棟` shipped `さんぼう … なんぼう`
//! (the on-row of `幢`, which is not in the corpus) while its 1–2 cells
//! already read `ひとむね / ふたむね`. The dictionaries name two rows for
//! `棟`, `むね` and `とう` (数え方単位辞典, NHK 放送用語); `ぼう` is not one
//! of them. Owner ruling 26.12.2026: the card carries the `むね` row.
//!
//! Corpus policy follows ADR-098: skip locally without the corpus, hard
//! failure in CI where the artifact guarantees it.
//!
//! Run: `cargo test -p origa --test counter_reading_contract`.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::fs;
use std::path::PathBuf;

fn counters_path() -> PathBuf {
    origa::corpus::cdn_dir()
        .join("counters")
        .join("counters.json")
}

/// The suffix's `(number, reading)` cells, in file order.
fn corpus_readings(suffix: &str) -> Option<Vec<(u8, String)>> {
    let path = counters_path();
    if !origa::corpus::corpus_available("counter_reading_contract", &path) {
        return None;
    }
    let text = fs::read_to_string(&path).expect("counters.json must be readable");
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("counters.json must parse as JSON");
    let counters = value
        .get("counters")
        .and_then(serde_json::Value::as_array)
        .expect("counters.json must carry a counters array");
    let entry = counters
        .iter()
        .find(|entry| entry.get("suffix").and_then(|v| v.as_str()) == Some(suffix))
        .unwrap_or_else(|| panic!("counters.json must carry the {suffix} entry"));
    Some(
        entry
            .get("readings")
            .and_then(|v| v.as_array())
            .expect("a counter entry must carry readings")
            .iter()
            .map(|cell| {
                let number = cell
                    .get("number")
                    .and_then(|v| v.as_u64())
                    .expect("a reading must carry its number") as u8;
                let reading = cell
                    .get("reading")
                    .and_then(|v| v.as_str())
                    .expect("a reading must carry its kana")
                    .to_owned();
                (number, reading)
            })
            .collect(),
    )
}

#[test]
fn mune_carries_the_mune_row_with_no_bou_cell() {
    // Arrange
    let Some(readings) = corpus_readings("棟") else {
        return;
    };

    // Act
    let row: Vec<(&u8, &str)> = readings.iter().map(|(n, r)| (n, r.as_str())).collect();

    // Assert: one row for 1–10 and 何, 0 = 何 last.
    let expected: [(&u8, &str); 11] = [
        (&1, "ひとむね"),
        (&2, "ふたむね"),
        (&3, "みむね"),
        (&4, "よんむね"),
        (&5, "ごむね"),
        (&6, "ろくむね"),
        (&7, "ななむね"),
        (&8, "はちむね"),
        (&9, "きゅうむね"),
        (&10, "じゅうむね"),
        (&0, "なんむね"),
    ];
    assert_eq!(row, expected, "棟 must carry the むね row (uwuwu#3136)");
}
