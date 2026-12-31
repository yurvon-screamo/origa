//! Corpus guard for uwuwu#2552: no token shown in a lesson may open an
//! empty popup (popup predicate true, but no translation and no grammar
//! text). Scans every example sentence and every phrase precompute key
//! through the production tokenize + lookup path. Measured serial time
//! 5m23s (2026-12-15, dev profile) — under the plan's 15-minute budget
//! for a single test in the CI `test` job. Allowlisted holes carry a
//! reason in `fixtures/popup_hole_allowlist.tsv`.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "translation_smoke/bootstrap.rs"]
mod bootstrap;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use origa::domain::{
    NativeLanguage, TokenTranslation, lookup_tokens_translations, split_japanese_sentences,
    token_has_popup, tokenize_text,
};

use bootstrap::{cdn_path, ensure_all_dictionaries};

#[derive(Deserialize)]
struct TextRow {
    x: String,
}

type HoleKey = (String, String, String); // surface, reading, pos debug

#[derive(Default)]
struct Hole {
    base_form: String,
    count: usize,
    sources: BTreeSet<String>,
    example: String,
}

/// Fail closed per universe (test-review Low, uwuwu#2552 delta): a guard
/// that scanned only one universe must fail, not pass half-green. The
/// caller reaches this only after dictionaries loaded, so an empty
/// universe means a broken corpus directory, not a missing local seed.
fn assert_universe_scanned(universe: &str, file_count: usize, dir_path: &Path) {
    assert!(
        file_count > 0,
        "popup_hole_scan: dictionaries loaded but no {universe} corpus files \
         found under {}; a guard that skips a whole universe must fail, not \
         pass on the other universe alone",
        dir_path.display()
    );
}

fn corpus_files() -> Vec<(String, PathBuf, &'static str)> {
    let mut files = Vec::new();
    for (dir, prefix, universe) in [
        ("examples/data", 's', "examples"),
        ("phrases/data", 'p', "phrases"),
    ] {
        let dir_path = cdn_path(dir.split('/').collect::<Vec<_>>().as_slice());
        let entries = std::fs::read_dir(&dir_path).unwrap_or_else(|e| {
            panic!(
                "popup_hole_scan: cannot read {universe} corpus dir {}: {e}; \
                 a universe that fails to list must fail the guard, not scan as empty",
                dir_path.display()
            )
        });
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.starts_with(prefix) && n.ends_with(".json"))
            .collect();
        names.sort();
        assert_universe_scanned(universe, names.len(), &dir_path);
        for name in names {
            files.push((name.clone(), dir_path.join(name), universe));
        }
    }
    files
}

fn units_for(file: &PathBuf, universe: &str) -> Vec<String> {
    let body =
        std::fs::read_to_string(file).unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
    let rows: Vec<TextRow> =
        serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {}: {e}", file.display()));
    let mut units = Vec::with_capacity(rows.len());
    for row in rows {
        if universe == "phrases" {
            // Same keys the phrase renderers tokenize: full text plus each
            // sentence from the domain splitter (build_phrase_precompute).
            units.push(row.x.clone());
            for sentence in split_japanese_sentences(&row.x) {
                if sentence != row.x {
                    units.push(sentence);
                }
            }
        } else {
            units.push(row.x);
        }
    }
    units
}

fn is_hole(token: &TokenTranslation) -> bool {
    let empty = |v: &Option<String>| v.as_deref().map(str::trim).unwrap_or("").is_empty();
    token_has_popup(token)
        && empty(&token.translation)
        && empty(&token.grammar_label)
        && empty(&token.grammar_description)
}

fn allowlist() -> HashSet<HoleKey> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/popup_hole_allowlist.tsv");
    let Ok(body) = std::fs::read_to_string(&path) else {
        return HashSet::new();
    };
    body.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let mut parts = l.split('\t');
            Some((
                parts.next()?.to_string(),
                parts.next()?.to_string(),
                parts.next()?.to_string(),
            ))
        })
        .collect()
}

fn scan_all() {
    if !ensure_all_dictionaries("popup_hole_scan") {
        return;
    }
    let files = corpus_files();
    assert!(
        !files.is_empty(),
        "popup_hole_scan: dictionaries loaded but no corpus files found under {}; \
         a guard that scans nothing must fail, not pass",
        cdn_path(&[]).display()
    );
    let allowed = allowlist();
    let mut holes: BTreeMap<HoleKey, Hole> = BTreeMap::new();
    let mut tokenize_errors: Vec<String> = Vec::new();
    for (name, path, universe) in files.iter() {
        for unit in units_for(path, universe) {
            let tokens = match tokenize_text(&unit) {
                Ok(tokens) => tokens,
                Err(e) => {
                    tokenize_errors.push(format!("{universe}:{name} {unit:?}: {e}"));
                    continue;
                },
            };
            let translations = lookup_tokens_translations(&tokens, &NativeLanguage::Russian, &unit);
            for token in &translations {
                if !is_hole(token) {
                    continue;
                }
                let key = (
                    token.surface_form.clone(),
                    token.reading.clone(),
                    format!("{:?}", token.pos),
                );
                let hole = holes.entry(key).or_insert_with(|| Hole {
                    base_form: token.base_form.clone(),
                    ..Default::default()
                });
                hole.count += 1;
                hole.sources.insert(format!("{universe}:{name}"));
                if hole.example.is_empty() {
                    hole.example = unit.clone();
                }
            }
        }
    }

    if let Ok(out) = std::env::var("ORIGA_HOLE_SCAN_OUT") {
        let mut lines = Vec::new();
        for ((surface, reading, pos), hole) in &holes {
            let rec = serde_json::json!({
                "surface": surface, "reading": reading, "pos": pos,
                "base_form": hole.base_form, "count": hole.count,
                "sources": hole.sources.iter().collect::<Vec<_>>(),
                "example": hole.example,
                "allowlisted": allowed.contains(&(surface.clone(), reading.clone(), pos.clone())),
            });
            lines.push(rec.to_string());
        }
        let path = out;
        std::fs::write(&path, lines.join("\n")).expect("write hole scan report");
    }

    let offenders: Vec<String> = holes
        .iter()
        .filter(|(key, _)| !allowed.contains(*key))
        .map(|((surface, reading, pos), hole)| {
            format!(
                "{surface} [{reading}] {pos} base={} count={} example={:?}",
                hole.base_form, hole.count, hole.example
            )
        })
        .collect();
    assert!(
        offenders.is_empty(),
        "popup_hole_scan: {} hole kinds open an empty popup \
         (first 50):\n{}",
        offenders.len(),
        offenders
            .iter()
            .take(50)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );

    // The allowlist must not rot: every entry must still be a live hole,
    // otherwise a future hole under a stale key would be masked silently.
    let hole_keys: HashSet<&HoleKey> = holes.keys().collect();
    let stale: Vec<String> = allowed
        .iter()
        .filter(|key| !hole_keys.contains(key))
        .map(|(surface, reading, pos)| format!("{surface} [{reading}] {pos}"))
        .collect();
    assert!(
        stale.is_empty(),
        "popup_hole_scan: {} stale allowlist entries no longer open an empty \
         popup (remove them from fixtures/popup_hole_allowlist.tsv):\n{}",
        stale.len(),
        stale
            .iter()
            .take(50)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );

    assert!(
        tokenize_errors.is_empty(),
        "popup_hole_scan: {} units failed to tokenize and were skipped \
         (first 10):\n{}",
        tokenize_errors.len(),
        tokenize_errors
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn popup_holes_empty_across_corpus() {
    scan_all();
}

/// BDD pin for the original hole (uwuwu#2552): the example sentence
/// `彼は働き盛りだ。` must tokenize through the production path into a
/// `働き盛り` token that opens a popup carrying a translation, and the
/// raw dictionary entry must hold a gloss in all four locales (the
/// production lookup silently falls back to EN for KO/VI, so a missing
/// KO/VI gloss would not redden the tokenize+lookup half alone).
#[test]
fn hatarakizakari_token_from_example_sentence_has_translation_and_popup() {
    // Arrange
    if !ensure_all_dictionaries("popup_hole_scan") {
        return;
    }
    let sentence = "彼は働き盛りだ。";

    // Act
    let tokens = origa::domain::tokenize_text(sentence).expect("example sentence tokenizes");
    let translations =
        origa::domain::lookup_tokens_translations(&tokens, &NativeLanguage::Russian, sentence);
    let word = translations
        .iter()
        .find(|t| t.surface_form == "働き盛り" || t.base_form == "働き盛り");

    // Assert
    let word = word.unwrap_or_else(|| {
        panic!(
            "no 働き盛り token in {sentence:?}; tokens: {:?}",
            translations
                .iter()
                .map(|t| (t.surface_form.clone(), t.base_form.clone(), t.pos.clone()))
                .collect::<Vec<_>>()
        )
    });
    assert!(
        token_has_popup(word),
        "働き盛り must open a popup on the example card"
    );
    let translation = word
        .translation
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| panic!("働き盛り popup translation is empty: {word:?}"));
    assert!(
        translation.contains("расцвет"),
        "働き盛り RU translation must carry the JMdict sense, got: {translation}"
    );
    assert!(
        word.reading == "ハタラキザカリ" || word.reading == "はたらきざかり",
        "働き盛り reading must be はたらきざかり, got: {}",
        word.reading
    );

    // Raw four-locale completeness for the same key (no EN fallback).
    let chunk_path = cdn_path(&["dictionary", "chunk_11.json"]);
    let body = std::fs::read_to_string(&chunk_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", chunk_path.display()));
    let chunk: serde_json::Value = serde_json::from_str(&body).expect("chunk_11 must parse");
    let entry = chunk
        .get("働き盛り")
        .unwrap_or_else(|| panic!("働き盛り entry missing from chunk_11"));
    for locale in ["ru", "en", "vi", "ko"] {
        let glosses = entry
            .get(locale)
            .and_then(|l| l.get("t"))
            .and_then(|t| t.as_array());
        assert!(
            glosses.is_some_and(|arr| arr
                .iter()
                .any(|g| g.as_str().is_some_and(|s| !s.trim().is_empty()))),
            "働き盛り entry must have a non-empty {locale} gloss"
        );
    }
}

/// Owner ruling (uwuwu#2552, «3 — имена некликабельны»): a token Sudachi
/// tags as a proper noun opens no popup, even mid-sentence on the
/// production tokenize+lookup path.
#[test]
fn proper_noun_token_from_sentence_stays_plain_text() {
    // Arrange
    if !ensure_all_dictionaries("popup_hole_scan") {
        return;
    }
    let sentence = "田中さんは学生です。";

    // Act
    let tokens = origa::domain::tokenize_text(sentence).expect("sentence tokenizes");
    let translations =
        origa::domain::lookup_tokens_translations(&tokens, &NativeLanguage::Russian, sentence);

    // Assert
    let named = translations
        .iter()
        .find(|t| t.pos == origa::domain::PartOfSpeech::ProperNoun)
        .unwrap_or_else(|| {
            panic!(
                "no ProperNoun token in {sentence:?}; tokens: {:?}",
                translations
                    .iter()
                    .map(|t| (t.surface_form.clone(), t.pos.clone()))
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        !token_has_popup(named),
        "proper noun {} must stay plain text",
        named.surface_form
    );
}

/// Guard-of-the-guard (test-review Low, uwuwu#2552 delta): an empty
/// universe must fail the scan loudly — the previous total-non-empty
/// assert let a missing `examples/data` or `phrases/data` directory scan
/// the other universe green.
#[test]
#[should_panic(expected = "no examples corpus files")]
fn empty_universe_makes_guard_fail_loudly() {
    // Arrange
    let dir_path = PathBuf::from("/nonexistent/examples/data");

    // Act / Assert
    assert_universe_scanned("examples", 0, &dir_path);
}

/// Guard-of-the-guard: every allowlist row must carry surface, reading,
/// POS and a non-empty reason, triples must be unique, and no row may be
/// a proper noun (those stay plain by the predicate, so an allowlist row
/// for one would be dead weight masking a predicate regression).
#[test]
fn popup_hole_allowlist_rows_have_reasons_and_unique_keys() {
    // Arrange
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/popup_hole_allowlist.tsv");
    let body =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

    // Act
    let rows: Vec<Vec<&str>> = body
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.split('\t').collect())
        .collect();

    // Assert
    assert!(!rows.is_empty(), "allowlist fixture must not be empty");
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    for row in &rows {
        assert_eq!(
            row.len(),
            4,
            "allowlist row must have 4 tab fields (surface, reading, pos, reason): {row:?}"
        );
        assert!(
            row.iter().take(3).all(|f| !f.trim().is_empty()),
            "allowlist key fields must be non-empty: {row:?}"
        );
        assert!(
            !row[3].trim().is_empty(),
            "allowlist row must carry a reason: {row:?}"
        );
        assert_ne!(
            row[2], "ProperNoun",
            "proper nouns stay plain by predicate and must not be allowlisted: {row:?}"
        );
        assert!(
            seen.insert((row[0].to_string(), row[1].to_string(), row[2].to_string())),
            "duplicate allowlist triple: {row:?}"
        );
    }
}

/// Raw-locale completeness: every dictionary entry must carry a non-empty
/// gloss list in all four locales. Production lookup silently falls back
/// to EN for KO/VI, so this reads the chunk JSON directly.
#[test]
fn dictionary_entries_have_all_four_locales() {
    if !ensure_all_dictionaries("popup_hole_scan") {
        return;
    }
    let dir = cdn_path(&["dictionary"]);
    let mut violations: Vec<String> = Vec::new();
    for n in 1..=11u8 {
        let path = dir.join(format!("chunk_{n:02}.json"));
        let body = match std::fs::read_to_string(&path) {
            Ok(b) => b,
            Err(_) => continue,
        };
        let parsed: serde_json::Value =
            serde_json::from_str(&body).expect("dictionary chunk must parse");
        let Some(map) = parsed.as_object() else {
            panic!("chunk_{n:02} must be a JSON object");
        };
        for (key, entry) in map {
            for locale in ["ru", "en", "vi", "ko"] {
                let glosses = entry
                    .get(locale)
                    .and_then(|l| l.get("t"))
                    .and_then(|t| t.as_array());
                let ok = glosses.is_some_and(|arr| {
                    arr.iter()
                        .any(|g| g.as_str().is_some_and(|s| !s.trim().is_empty()))
                });
                if !ok {
                    violations.push(format!("chunk_{n:02}:{key}:{locale}"));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "dictionary entries with empty locales ({}): {}",
        violations.len(),
        violations
            .iter()
            .take(50)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
}
