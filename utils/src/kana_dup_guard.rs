//! Corpus loading and Sudachi pass for the kana-duplicate guard
//! (uwuwu#3599). The command (`guard-kana-dups`) only reads the corpus and
//! writes the explicitly named output paths; dictionary entries on disk are
//! never touched.

use crate::kana_dup_classifier::{
    ReadingIndex, SudachiTokenView, build_reading_index, classify_candidate, has_kanji,
    sudachi_reading_for_key,
};
use origa::domain::{OrigaError, PartOfSpeech, tokenize_text};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

fn err(reason: String) -> OrigaError {
    // File/JSON failures of the guard itself; genuine tokenizer failures
    // propagate their own OrigaError variant from tokenize_text.
    OrigaError::RepositoryError { reason }
}

/// Loads every `dictionary/chunk_*.json` under the corpus root. A key in
/// two chunks keeps the first chunk by file name (the audit script's
/// `setdefault`): files are visited in sorted order.
pub fn load_dictionary_entries(cdn_dir: &Path) -> Result<HashMap<String, Value>, OrigaError> {
    let dict_dir = cdn_dir.join("dictionary");
    let mut names: Vec<String> = Vec::new();
    let read_dir = fs::read_dir(&dict_dir)
        .map_err(|e| err(format!("cannot list {}: {e}", dict_dir.display())))?;
    for entry in read_dir {
        let entry = entry.map_err(|e| err(format!("cannot read {}: {e}", dict_dir.display())))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("chunk_") && name.ends_with(".json") {
            names.push(name);
        }
    }
    names.sort();

    let mut entries: HashMap<String, Value> = HashMap::new();
    for name in names {
        let path = dict_dir.join(&name);
        let text = fs::read_to_string(&path)
            .map_err(|e| err(format!("cannot read {}: {e}", path.display())))?;
        let chunk: BTreeMap<String, Value> = serde_json::from_str(&text)
            .map_err(|e| err(format!("invalid JSON in {}: {e}", path.display())))?;
        for (key, value) in chunk {
            entries.entry(key).or_insert(value);
        }
    }
    Ok(entries)
}

/// Parses `dictionaries/JmdictFurigana.txt` (`surface|reading` lines, BOM
/// tolerant) into pairs in file order.
pub fn load_furigana_pairs(cdn_dir: &Path) -> Result<Vec<(String, String)>, OrigaError> {
    let path = cdn_dir.join("dictionaries").join("JmdictFurigana.txt");
    let text = fs::read_to_string(&path)
        .map_err(|e| err(format!("cannot read {}: {e}", path.display())))?;
    let mut pairs = Vec::new();
    for line in text.strip_prefix('\u{feff}').unwrap_or(&text).lines() {
        // Fields are `surface|reading|annotations`: the reading is the
        // second field, everything after the next separator is dropped.
        let mut parts = line.trim_end_matches('\r').split('|');
        let (Some(surface), Some(reading)) = (parts.next(), parts.next()) else {
            continue;
        };
        if !surface.is_empty() {
            pairs.push((surface.to_string(), reading.trim().to_string()));
        }
    }
    Ok(pairs)
}

/// One tokenization outcome for the Sudachi pass.
pub struct SudachiPass {
    /// `(key, normalized reading)` pairs accepted by the token filter.
    pub pairs: Vec<(String, String)>,
    /// Kanji keys whose tokenization did not yield a usable reading
    /// (split compounds, wrong base form, non-proper POS, empty reading).
    pub residue: usize,
}

/// Runs the Sudachi pass over kanji keys through the injected tokenizer
/// (production: `origa::domain::tokenize_text`).
pub fn build_sudachi_pairs<F>(
    kanji_keys: &[String],
    mut tokenize: F,
) -> Result<SudachiPass, OrigaError>
where
    F: FnMut(&str) -> Result<Vec<SudachiTokenView>, OrigaError>,
{
    let mut pass = SudachiPass {
        pairs: Vec::new(),
        residue: 0,
    };
    for key in kanji_keys {
        let tokens = tokenize(key)?;
        match sudachi_reading_for_key(key, &tokens) {
            Some(reading) => pass.pairs.push((key.clone(), reading)),
            None => pass.residue += 1,
        }
    }
    Ok(pass)
}

fn token_views(tokens: &[origa::domain::TokenInfo]) -> Vec<SudachiTokenView> {
    tokens
        .iter()
        .map(|token| SudachiTokenView {
            orthographic_base_form: token.orthographic_base_form().to_string(),
            phonological_base_form: token.phonological_base_form().to_string(),
            is_proper_noun: token.part_of_speech() == &PartOfSpeech::ProperNoun,
        })
        .collect()
}

/// Summary counters printed by the command run.
#[derive(Debug, Default, Clone, Copy)]
pub struct GuardSummary {
    pub total: usize,
    pub rejected: usize,
    pub accepted: usize,
    pub accepted_warn: usize,
    pub sudachi_pairs: usize,
    pub sudachi_residue: usize,
}

/// Full guard run: reads the candidate map and the corpus, writes the
/// accepted map and the JSONL report to the named paths only. Rejections
/// are data, not errors; only input/corpus failures return `Err`.
pub fn run_guard(
    candidates_path: &Path,
    accepted_path: &Path,
    report_path: &Path,
    cdn_dir: &Path,
    sudachi_injected: Option<&[(String, String)]>,
) -> Result<GuardSummary, OrigaError> {
    let candidates_text = fs::read_to_string(candidates_path)
        .map_err(|e| err(format!("cannot read {}: {e}", candidates_path.display())))?;
    let candidates: BTreeMap<String, Value> =
        serde_json::from_str(&candidates_text).map_err(|e| {
            err(format!(
                "invalid JSON in {}: {e}",
                candidates_path.display()
            ))
        })?;

    let dictionary = load_dictionary_entries(cdn_dir)?;
    let furigana_pairs = load_furigana_pairs(cdn_dir)?;
    let dictionary_keys: HashSet<String> = dictionary.keys().cloned().collect();

    let mut kanji_keys: Vec<String> = dictionary_keys
        .iter()
        .filter(|key| has_kanji(key))
        .cloned()
        .collect();
    kanji_keys.sort();

    let (sudachi_pairs, sudachi_residue) = match sudachi_injected {
        Some(injected) => (injected.to_vec(), 0),
        None => {
            // One corpus root for everything: chunks, furigana and the
            // Sudachi dictionary all resolve under the same cdn_dir.
            let sudachi_dir = cdn_dir
                .join("dictionaries")
                .join(origa::domain::SUDACHIDICT_DIR);
            crate::dictionary::load_dictionary_from(Some(&sudachi_dir))?;
            let pass = build_sudachi_pairs(&kanji_keys, |key| {
                tokenize_text(key).map(|tokens| token_views(&tokens))
            })?;
            (pass.pairs, pass.residue)
        },
    };

    let index: ReadingIndex =
        build_reading_index(&dictionary_keys, &furigana_pairs, &sudachi_pairs);

    let mut accepted: BTreeMap<String, Value> = BTreeMap::new();
    let mut report_lines: Vec<String> = Vec::new();
    let mut summary = GuardSummary {
        sudachi_pairs: sudachi_pairs.len(),
        sudachi_residue,
        ..GuardSummary::default()
    };
    for (key, entry) in &candidates {
        summary.total += 1;
        let report = classify_candidate(key, entry, &dictionary, &index);
        match report.verdict {
            crate::kana_dup_classifier::Verdict::Reject => summary.rejected += 1,
            crate::kana_dup_classifier::Verdict::Accept => {
                summary.accepted += 1;
                accepted.insert(key.clone(), entry.clone());
            },
            crate::kana_dup_classifier::Verdict::AcceptWarn => {
                summary.accepted_warn += 1;
                summary.accepted += 1;
                accepted.insert(key.clone(), entry.clone());
            },
        }
        let line = serde_json::to_string(&report)
            .map_err(|e| err(format!("cannot encode report for {key}: {e}")))?;
        report_lines.push(line);
    }

    let accepted_text = serde_json::to_string_pretty(&accepted)
        .map_err(|e| err(format!("cannot encode accepted map: {e}")))?;
    let mut report_text = String::new();
    for line in &report_lines {
        report_text.push_str(line);
        report_text.push('\n');
    }

    // Both outputs land via same-directory temp files renamed into place:
    // a failure while writing either leaves the previous outputs untouched
    // instead of a half-written accepted map without its report.
    let accepted_tmp = temp_sibling(accepted_path);
    let report_tmp = temp_sibling(report_path);
    let write_tmp = |path: &Path, content: &str| -> Result<(), OrigaError> {
        fs::write(path, content).map_err(|e| err(format!("cannot write {}: {e}", path.display())))
    };
    write_tmp(&report_tmp, &report_text)?;
    if let Err(e) = write_tmp(&accepted_tmp, &format!("{accepted_text}\n")) {
        let _ = fs::remove_file(&report_tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&report_tmp, report_path) {
        let _ = fs::remove_file(&report_tmp);
        let _ = fs::remove_file(&accepted_tmp);
        return Err(err(format!(
            "cannot install {}: {e}",
            report_path.display()
        )));
    }
    if let Err(e) = fs::rename(&accepted_tmp, accepted_path) {
        let _ = fs::remove_file(&accepted_tmp);
        return Err(err(format!(
            "cannot install {}: {e}",
            accepted_path.display()
        )));
    }
    Ok(summary)
}

fn temp_sibling(path: &Path) -> std::path::PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_string());
    name.push_str(&format!(".tmp{}", std::process::id()));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_fixture() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "origa-kana-dup-guard-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let dict_dir = dir.join("dictionary");
        let dicts_dir = dir.join("dictionaries");
        std::fs::create_dir_all(&dict_dir).expect("fixture dict dir");
        std::fs::create_dir_all(&dicts_dir).expect("fixture dictionaries dir");
        // 大分 lives in the earlier chunk; its furigana reading is だいぶん,
        // never おおいた (the audit blind spot).
        std::fs::write(
            dict_dir.join("chunk_04.json"),
            r#"{"大分": {"ru": {"t": ["Оита (префектура и город на Кюсю)"]}, "en": {"t": ["Oita"]}}}"#,
        )
        .expect("fixture chunk_04");
        std::fs::write(
            dicts_dir.join("JmdictFurigana.txt"),
            "大分|ダイブン\n大分|ダイブ\n",
        )
        .expect("fixture furigana");
        dir
    }

    #[test]
    fn oita_anchor_passes_without_sudachi_and_is_rejected_with_it() {
        // Arrange: fixture corpus + the オオイタ candidate (same gloss heads).
        let dir = write_fixture();
        let candidate = dir.join("candidates.json");
        std::fs::write(
            &candidate,
            r#"{"オオイタ": {"ru": {"t": ["Оита (префектура)"]}, "en": {"t": ["Oita"]}}}"#,
        )
        .expect("fixture candidates");

        // Act: furigana only, then with the injected Sudachi reading.
        let accepted_plain = dir.join("accepted-plain.json");
        let report_plain = dir.join("report-plain.jsonl");
        run_guard(&candidate, &accepted_plain, &report_plain, &dir, Some(&[]))
            .expect("guard run without sudachi");
        let accepted_sudachi = dir.join("accepted-sudachi.json");
        let report_sudachi = dir.join("report-sudachi.jsonl");
        let injected = vec![("大分".to_string(), "おおいた".to_string())];
        run_guard(
            &candidate,
            &accepted_sudachi,
            &report_sudachi,
            &dir,
            Some(&injected),
        )
        .expect("guard run with sudachi");

        // Assert
        let plain_report = std::fs::read_to_string(&report_plain).expect("plain report");
        assert!(
            plain_report.contains("\"verdict\":\"accept\""),
            "{plain_report}"
        );
        assert!(plain_report.contains("\"K2\""), "{plain_report}");
        let sudachi_report = std::fs::read_to_string(&report_sudachi).expect("sudachi report");
        assert!(
            sudachi_report.contains("\"verdict\":\"reject\""),
            "{sudachi_report}"
        );
        assert!(sudachi_report.contains("\"K3\""), "{sudachi_report}");
        assert!(sudachi_report.contains("大分"), "{sudachi_report}");
        assert!(sudachi_report.contains("\"sudachi\""), "{sudachi_report}");
        let accepted_text = std::fs::read_to_string(&accepted_sudachi).expect("accepted map");
        assert!(!accepted_text.contains("オオイタ"), "{accepted_text}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Production bridge pin (UC-3): the real tokenizer path
    /// (`tokenize_text` -> `token_views` -> `build_sudachi_pairs`) yields
    /// the proper-noun readings the injected fixture only simulates.
    /// Corpus-gated like the neighbor corpus tests: absent corpus logs the
    /// `[skip]` marker and bails out locally; a present corpus must pass.
    #[test]
    fn sudachi_bridge_reads_proper_noun_readings_from_live_dictionary() {
        // Arrange
        let dict_dir = origa::corpus::cdn_dir()
            .join("dictionaries")
            .join(origa::domain::SUDACHIDICT_DIR);
        if !dict_dir.exists() {
            eprintln!(
                "[skip] sudachi bridge: local corpus not found at {}",
                dict_dir.display()
            );
            return;
        }
        crate::dictionary::load_dictionary_from(Some(&dict_dir))
            .expect("sudachi dictionary must load from the corpus");

        // Act
        let keys = vec!["大分".to_string(), "上野".to_string()];
        let pass = build_sudachi_pairs(&keys, |key| {
            tokenize_text(key).map(|tokens| token_views(&tokens))
        })
        .expect("sudachi pass over the anchor keys");

        // Assert
        assert_eq!(
            pass.pairs,
            vec![
                ("大分".to_string(), "おおいた".to_string()),
                ("上野".to_string(), "うえの".to_string()),
            ]
        );
        assert_eq!(pass.residue, 0);
    }
}
