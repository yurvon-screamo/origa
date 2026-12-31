//! Corpus guard for the RU gloss of phrase 驚くのが遅い (uwuwu #1888).
//!
//! Repro (owner screenshot, 03.12.2026): the test card showed the RU answer
//! «Они медленно реагируют на неожиданные события, проявляя удивление.» — a
//! free paraphrase that invents a subject and circumstances absent from the
//! Japanese fragment. The sanctioned gloss (owner, 11.12.2026) is the literal
//! equivalent «Медленно удивляются.»; EN/VI/KO stay untouched.
//!
//! Corpus-dependent: skips with a `[skip]` marker when the local CDN corpus
//! is absent; in CI the same absence fails loudly (mirrors
//! `well_known_sets_audit`). Run explicitly with:
//!   `cargo test -p origa --test phrase_data_audit`

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

const ENTRY_ID: &str = "0000000000XD655GX6N9WCZM14";
const EXPECTED_JA: &str = "驚くのが遅い";
const EXPECTED_RU: &str = "Медленно удивляются.";
const EXPECTED_EN: &str = "They are slow to react with surprise.";
const EXPECTED_VI: &str = "Họ phản ứng chậm trước sự ngạc nhiên.";
const EXPECTED_KO: &str = "놀라는 반응이 느리다.";

#[derive(Clone, Deserialize)]
struct PhraseEntry {
    i: String,
    x: String,
    ru: String,
    en: String,
    vi: String,
    ko: String,
}

fn cdn_dir() -> PathBuf {
    origa::corpus::cdn_dir()
}

fn load_chunk() -> Option<Vec<PhraseEntry>> {
    let path = cdn_dir().join("phrases").join("data").join("p0181.json");
    if !origa::corpus::corpus_available("phrase_data_audit", &path) {
        return None;
    }
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let parsed: Vec<PhraseEntry> = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()));
    Some(parsed)
}

fn load_bundle_chunk() -> Option<Vec<PhraseEntry>> {
    let path = cdn_dir().join("phrases").join("data_bundle_5.json");
    if !origa::corpus::corpus_available("phrase_data_audit", &path) {
        return None;
    }
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let parsed: BTreeMap<String, Vec<PhraseEntry>> = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()));
    Some(parsed.get("p0181").cloned().unwrap_or_default())
}

fn assert_entry(entry: &PhraseEntry, source: &str) {
    assert_eq!(entry.x, EXPECTED_JA, "{source}: Japanese surface changed");
    assert_eq!(
        entry.ru, EXPECTED_RU,
        "{source}: RU gloss must be the literal equivalent, \
         without the invented subject or circumstances"
    );
    for banned in ["Они", "неожиданные события", "проявляя удивление"]
    {
        assert!(
            !entry.ru.contains(banned),
            "{source}: paraphrase fragment {banned:?} must not remain: {:?}",
            entry.ru
        );
    }
    assert_eq!(entry.en, EXPECTED_EN, "{source}: EN gloss changed");
    assert_eq!(entry.vi, EXPECTED_VI, "{source}: VI gloss changed");
    assert_eq!(entry.ko, EXPECTED_KO, "{source}: KO gloss changed");
}

#[test]
fn odoroku_no_ga_osoi_ru_gloss_is_literal_not_paraphrase() {
    // Arrange
    let Some(entries) = load_chunk() else {
        return;
    };

    // Act
    let entry = entries
        .iter()
        .find(|e| e.i == ENTRY_ID)
        .unwrap_or_else(|| panic!("entry {ENTRY_ID} must exist in p0181.json"));

    // Assert
    assert_entry(entry, "p0181.json");
}

#[test]
fn odoroku_no_ga_osoi_ru_gloss_is_literal_in_bundle5() {
    // Arrange
    let Some(entries) = load_bundle_chunk() else {
        return;
    };

    // Act
    let entry = entries
        .iter()
        .find(|e| e.i == ENTRY_ID)
        .unwrap_or_else(|| panic!("entry {ENTRY_ID} must exist in data_bundle_5.json"));

    // Assert
    assert_entry(entry, "data_bundle_5.json[p0181]");
}
