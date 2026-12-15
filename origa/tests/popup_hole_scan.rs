//! Corpus guard for uwuwu#2552: no token shown in a lesson may open an
//! empty popup (popup predicate true, but no translation and no grammar
//! text). Scans every example sentence and every phrase precompute key
//! through the production tokenize + lookup path. Measured serial time
//! 5m23s (2026-12-15, dev profile) — under the plan's 15-minute budget
//! for a single test in the CI `test` job. Allowlisted holes carry a
//! reason in `fixtures/popup_hole_allowlist.tsv`.

#[path = "translation_smoke/bootstrap.rs"]
mod bootstrap;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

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

fn corpus_files() -> Vec<(String, PathBuf, &'static str)> {
    let mut files = Vec::new();
    for (dir, prefix, universe) in [
        ("examples/data", 's', "examples"),
        ("phrases/data", 'p', "phrases"),
    ] {
        let dir_path = cdn_path(dir.split('/').collect::<Vec<_>>().as_slice());
        let mut names: Vec<String> = match std::fs::read_dir(&dir_path) {
            Ok(entries) => entries
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.starts_with(prefix) && n.ends_with(".json"))
                .collect(),
            Err(_) => Vec::new(),
        };
        names.sort();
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
