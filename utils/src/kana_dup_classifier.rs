//! Kana-duplicate classifier (uwuwu#3599): the single shared port of the
//! origa#3226 audit script for the whole kana-duplicate package. Slices 0-1
//! of origa#3600 call this module instead of keeping a second classifier;
//! a criterion change ordered by the owner lands in this one point.
//!
//! Rule (frozen from the audit script): glosses come from the ru+en lists
//! (trimmed, lowercased). A gloss matches a dictionary entry when it equals
//! one of the entry's glosses or its head (first
//! `[0-9a-zа-яё]` token, lowercased) equals the head of any of the entry's
//! glosses. `cov` is the fraction of the candidate's glosses matched by an
//! entry; `best` is the maximum `cov` over candidate entries, `union` the
//! coverage of the matched-gloss union. Reject as K3 when `best >= 0.8`,
//! as K1 when `union >= 0.8`, `best < 0.8` and at least two entries
//! contribute. The band `best` in `[0.5, 0.8)` passes with a warning.

use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub use crate::kana_dup_gloss::{gloss_head, gloss_list, has_kanji, is_kana_only, kata_to_hira};
pub(crate) use crate::kana_dup_gloss::{match_keys_of, matched_gloss_indices};

/// Coverage threshold for a K3 rejection (audit origa#3226).
pub const REJECT_BEST: f64 = 0.8;
/// Lower edge of the warn-and-pass band (audit class K0a).
pub const WARN_BEST: f64 = 0.5;

/// Where a pair entry's reading came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingSource {
    Furigana,
    Sudachi,
}

impl ReadingSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ReadingSource::Furigana => "furigana",
            ReadingSource::Sudachi => "sudachi",
        }
    }
}

/// One kanji entry sharing the candidate's normalized reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairCandidate {
    pub surface: String,
    pub source: ReadingSource,
}

/// Reading (normalized katakana to hiragana) to kanji pair candidates.
#[derive(Debug, Default)]
pub struct ReadingIndex {
    by_reading: HashMap<String, Vec<PairCandidate>>,
}

impl ReadingIndex {
    /// Candidates for a normalized reading, excluding the key itself.
    pub fn candidates_for(&self, normalized_reading: &str, key: &str) -> Vec<PairCandidate> {
        self.by_reading
            .get(normalized_reading)
            .map(|pairs| {
                pairs
                    .iter()
                    .filter(|pair| pair.surface != key)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Builds the reading index from furigana pairs and injected Sudachi pairs.
///
/// Mirrors the audit script: duplicate `(surface, reading)` pairs collapse,
/// a pair enters the index only when the surface carries kanji, is present
/// in the dictionary and differs from the normalized reading. A surface
/// present through both sources keeps the `furigana` source (the primary).
pub fn build_reading_index(
    dictionary_keys: &HashSet<String>,
    furigana_pairs: &[(String, String)],
    sudachi_pairs: &[(String, String)],
) -> ReadingIndex {
    let mut by_reading: HashMap<String, Vec<PairCandidate>> = HashMap::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for (source, pairs) in [
        (ReadingSource::Furigana, furigana_pairs),
        (ReadingSource::Sudachi, sudachi_pairs),
    ] {
        for (surface, raw_reading) in pairs {
            let reading = kata_to_hira(raw_reading);
            if !seen.insert((surface.clone(), reading.clone())) {
                continue;
            }
            if !has_kanji(surface) || !dictionary_keys.contains(surface) || *surface == reading {
                continue;
            }
            let entry = by_reading.entry(reading).or_default();
            if entry.iter().any(|pair| pair.surface == *surface) {
                continue;
            }
            entry.push(PairCandidate {
                surface: surface.clone(),
                source,
            });
        }
    }
    ReadingIndex { by_reading }
}

/// Guard verdict for one candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Accept,
    AcceptWarn,
    Reject,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Accept => "accept",
            Verdict::AcceptWarn => "accept_warn",
            Verdict::Reject => "reject",
        }
    }
}

/// One pair entry in the report, with its coverage of the candidate.
#[derive(Debug, Clone, Serialize)]
pub struct ReportPair {
    pub key: String,
    pub cov: f64,
    pub source: ReadingSource,
}

/// JSONL report line for one candidate.
#[derive(Debug, Clone, Serialize)]
pub struct CandidateReport {
    pub key: String,
    pub verdict: Verdict,
    /// Audit class: K3/K1 on rejection, K0a/K0/K2 on a pass, null for a
    /// non-kana key that never entered the rule.
    pub class: Option<String>,
    pub best: f64,
    pub union: f64,
    pub pairs: Vec<ReportPair>,
    /// Why a non-rejecting verdict happened (absent-gloss pass, no pair).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Classifies one candidate against the dictionary entries and reading
/// index. Pure: no corpus IO, so the pins run on synthetic maps.
pub fn classify_candidate(
    key: &str,
    entry: &Value,
    dictionary: &HashMap<String, Value>,
    index: &ReadingIndex,
) -> CandidateReport {
    let base = |verdict: Verdict,
                class: Option<&str>,
                best: f64,
                union: f64,
                pairs: Vec<ReportPair>,
                reason: Option<&str>|
     -> CandidateReport {
        CandidateReport {
            key: key.to_string(),
            verdict,
            class: class.map(ToString::to_string),
            best,
            union,
            pairs,
            reason: reason.map(ToString::to_string),
        }
    };

    if !is_kana_only(key) {
        return base(
            Verdict::Accept,
            None,
            0.0,
            0.0,
            Vec::new(),
            Some("not-kana"),
        );
    }
    let candidates = index.candidates_for(&kata_to_hira(key), key);
    if candidates.is_empty() {
        return base(Verdict::Accept, Some("K2"), 0.0, 0.0, Vec::new(), None);
    }
    let glosses = gloss_list(entry);
    if glosses.is_empty() {
        return base(
            Verdict::Accept,
            Some("K0"),
            0.0,
            0.0,
            Vec::new(),
            Some("no-glosses"),
        );
    }

    let total = glosses.len() as f64;
    let mut per_pair: Vec<(ReportPair, Vec<usize>)> = Vec::new();
    let mut union_set: HashSet<usize> = HashSet::new();
    for candidate in &candidates {
        let Some(pair_entry) = dictionary.get(&candidate.surface) else {
            continue;
        };
        let matched = matched_gloss_indices(&glosses, &match_keys_of(pair_entry));
        union_set.extend(matched.iter().copied());
        per_pair.push((
            ReportPair {
                key: candidate.surface.clone(),
                cov: matched.len() as f64 / total,
                source: candidate.source,
            },
            matched,
        ));
    }
    per_pair.sort_by(|a, b| {
        b.0.cov
            .partial_cmp(&a.0.cov)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.key.cmp(&b.0.key))
    });
    let best = per_pair.first().map(|(pair, _)| pair.cov).unwrap_or(0.0);
    let union = union_set.len() as f64 / total;
    let contributors = per_pair
        .iter()
        .filter(|(_, matched)| !matched.is_empty())
        .count();
    let pairs: Vec<ReportPair> = per_pair
        .into_iter()
        .filter(|(_pair, matched)| !matched.is_empty())
        .map(|(pair, _)| pair)
        .collect();

    if best >= REJECT_BEST {
        base(Verdict::Reject, Some("K3"), best, union, pairs, None)
    } else if union >= REJECT_BEST && contributors >= 2 {
        base(Verdict::Reject, Some("K1"), best, union, pairs, None)
    } else if best >= WARN_BEST {
        let class = if (best - union).abs() < 1e-9 {
            "K0a"
        } else {
            "K0"
        };
        base(Verdict::AcceptWarn, Some(class), best, union, pairs, None)
    } else {
        base(Verdict::Accept, Some("K0"), best, union, pairs, None)
    }
}

/// Minimal token view the Sudachi filter decides on. The production
/// tokenizer maps `TokenInfo` onto it; tests feed synthetic views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SudachiTokenView {
    pub orthographic_base_form: String,
    pub phonological_base_form: String,
    pub is_proper_noun: bool,
}

/// Sudachi reading for a dictionary key: exactly one proper-noun token whose
/// base form equals the key and whose reading is non-empty kana, normalized
/// katakana to hiragana. Anything else (split compounds included) yields
/// `None` and counts as residue for the caller.
pub fn sudachi_reading_for_key(key: &str, tokens: &[SudachiTokenView]) -> Option<String> {
    let [token] = tokens else { return None };
    if !token.is_proper_noun
        || token.orthographic_base_form != key
        || token.phonological_base_form.is_empty()
        || !is_kana_only(&token.phonological_base_form)
    {
        return None;
    }
    Some(kata_to_hira(&token.phonological_base_form))
}

#[cfg(test)]
#[path = "kana_dup_classifier_tests.rs"]
mod tests;
