//! Contract for the checked word key (uwuwu#1759, uwuwu#1865).
//!
//! Re-derives the frozen alias table from the canonical CDN corpus and
//! compares it with the committed source; rebuild procedure — in the repo
//! AGENTS.md, «CDN / S3». Corpus
//! drift from the committed pin is a `[skip]` with a marker locally, not a
//! red test on a foreign PR; in CI the same drift and corpus absence fail
//! loudly because the artifact supplies both (ADR-080 / ADR-083).
//!
//! The table has five sources, each re-derived here:
//!
//! * tokenizer alias rule `#1759` — base form and checked variants;
//! * `A` — base and い-form share a reading;
//! * `B` — い-form reads as a base reading plus い, and the first three
//!   English glosses of the base meet the glosses of the い-form at word
//!   level (service words filtered);
//! * `T` — same gloss gate, base is a single kanji key;
//! * `R` — the い-form reads as a kun-reading of the base kanji.
//!
//! Curated exceptions and reversals are listed below; they are part of the
//! contract, not an escape hatch.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::Path;

use flate2::read::DeflateDecoder;
use origa::dictionary::furigana_dict::{FuriganaEntry, get_furigana_dict, init_furigana_dict};
use origa::dictionary::kanji::{KanjiData, get_all_kanji, get_kanji_info, init_kanji};
use origa::dictionary::vocabulary::{VocabularyChunkData, get_translations, init_vocabulary};
use origa::domain::{
    DictionaryData, NativeLanguage, SUDACHIDICT_DIR, init_dictionary, is_dictionary_loaded,
    tokenize_text,
};
use sha2::{Digest, Sha256};

const PIN: &str = include_str!("../../origa/tests/fixtures/word_identity_corpus.sha256");
const AUDIT: [&str; 11] = [
    "序で",
    "さんご礁",
    "夾竹桃",
    "不縹緻",
    "下貼",
    "御湿",
    "喩え",
    "土窯",
    "切れ",
    "続き",
    "合い駒",
];
/// Ten rows of the first review round plus three checked exceptions.
const VERDICTS: [(&str, &str); 13] = [
    ("ご朱印", "御朱印"),
    ("さつま揚げ", "薩摩揚げ"),
    ("壱", "一"),
    ("慄く", "戦く"),
    ("祭り", "祭"),
    ("著わす", "著す"),
    ("賜わる", "賜る"),
    ("ご詠歌", "御詠歌"),
    ("どう喝", "恫喝"),
    ("世嗣", "世継ぎ"),
    ("たべる", "食べる"),
    ("たべました", "食べる"),
    ("食べました", "食べる"),
];

/// Pairs the gates would take but whose merge would move another word.
const CURATED_EXCEPTIONS: [(&str, &str); 12] = [
    ("大", "大い"),
    ("懶", "懶い"),
    ("朱", "朱い"),
    ("長", "長い"),
    ("永", "永い"),
    ("報", "報い"),
    ("行", "行い"),
    ("意地悪", "意地悪い"),
    ("円", "円い"),
    ("旨", "旨い"),
    ("番", "番い"),
    ("故", "故い"),
];

/// Group B pair that enters through the reading rule instead.
const ROUTED_TO_R: (&str, &str) = ("酸", "酸い");

/// Curated rows whose canonical is the base, not the い-form.
const REVERSALS: [(&str, &str); 3] = [("兄い", "兄"), ("真っ白い", "真っ白"), ("真白い", "真白")];

/// Curated い-form row the reading rule misses: かたい, にくい, がたい do not
/// derive from the kun-reading むずかしい of 難.
const CURATED_R_ROW: (&str, &str) = ("難", "難い");

/// Service words of the gloss gate.
const GLOSS_STOP_WORDS: [&str; 15] = [
    "a", "an", "the", "of", "to", "in", "with", "or", "and", "for", "be", "is", "it", "on", "by",
];

const EXPECTED_CLASS: usize = 189;
const EXPECTED_GROUP_A: usize = 88;
const EXPECTED_GROUP_B: usize = 45;
const EXPECTED_GROUP_C: usize = 56;
const EXPECTED_B_GATE: usize = 40;
const EXPECTED_T_POOL: usize = 40;
const EXPECTED_T: usize = 36;
const EXPECTED_R_POOL: usize = 79;
const EXPECTED_R_REMAINING: usize = 34;
const EXPECTED_ALIASES: usize = 242;

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn sha256(path: &Path) -> Option<String> {
    fs::read(path)
        .ok()
        .map(|bytes| hex(&Sha256::digest(&bytes)))
}

fn corpus_drifted(root: &Path) -> bool {
    for line in PIN.lines() {
        let Some((pinned, relative)) = line.split_once("  ") else {
            panic!("malformed pin line in word_identity_corpus.sha256: {line}");
        };
        let path = root.join(relative.trim());
        match sha256(&path) {
            None => {
                if origa::corpus::corpus_available("word identity table", &path) {
                    panic!(
                        "word identity table: {} is readable but could not be hashed",
                        path.display()
                    );
                }
                return true;
            },
            Some(seen) => {
                if !origa::corpus::corpus_pin_matches("word identity table", &path, &seen, pinned) {
                    return true;
                }
            },
        }
    }
    false
}

fn decompress(bytes: Vec<u8>) -> Vec<u8> {
    let mut decoder = DeflateDecoder::new(&bytes[..]);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).expect("corpus file deflate");
    out
}

fn read_deflated(root: &Path, relative: &str) -> Vec<u8> {
    let path = root.join(relative);
    decompress(fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

fn init_corpus(root: &Path) -> bool {
    if !is_dictionary_loaded() {
        let dir = root.join("dictionaries").join(SUDACHIDICT_DIR);
        if !origa::corpus::corpus_available("word identity table", &dir) {
            return false;
        }
        let data = DictionaryData {
            char_def: read_deflated(
                root,
                &format!("dictionaries/{SUDACHIDICT_DIR}/char_def.bin"),
            ),
            matrix: read_deflated(root, &format!("dictionaries/{SUDACHIDICT_DIR}/matrix.mtx")),
            dict_trie: read_deflated(root, &format!("dictionaries/{SUDACHIDICT_DIR}/dict.trie")),
            dict_vals_idx: read_deflated(
                root,
                &format!("dictionaries/{SUDACHIDICT_DIR}/dict.valsidx"),
            ),
            dict_vals: read_deflated(root, &format!("dictionaries/{SUDACHIDICT_DIR}/dict.vals")),
            unk: read_deflated(root, &format!("dictionaries/{SUDACHIDICT_DIR}/unk.bin")),
            words_idx: read_deflated(
                root,
                &format!("dictionaries/{SUDACHIDICT_DIR}/dict.wordsidx"),
            ),
            words: read_deflated(root, &format!("dictionaries/{SUDACHIDICT_DIR}/dict.words")),
            metadata: fs::read(root.join(format!("dictionaries/{SUDACHIDICT_DIR}/metadata.json")))
                .expect("SudachiDict metadata"),
        };
        if init_dictionary(data).is_err() && !is_dictionary_loaded() {
            panic!("failed to init SudachiDict");
        }
    }

    let read_chunk = |n: u8| {
        let name = format!("chunk_{n:02}.json");
        fs::read_to_string(root.join("dictionary").join(&name))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let chunks = VocabularyChunkData {
        chunk_01: read_chunk(1),
        chunk_02: read_chunk(2),
        chunk_03: read_chunk(3),
        chunk_04: read_chunk(4),
        chunk_05: read_chunk(5),
        chunk_06: read_chunk(6),
        chunk_07: read_chunk(7),
        chunk_08: read_chunk(8),
        chunk_09: read_chunk(9),
        chunk_10: read_chunk(10),
        chunk_11: read_chunk(11),
    };
    if init_vocabulary(chunks).is_err() {
        panic!("failed to init vocabulary dictionary");
    }

    let kanji_json = fs::read_to_string(root.join("dictionary/kanji.json")).expect("kanji.json");
    init_kanji(KanjiData { kanji_json }).expect("failed to init kanji dictionary");

    let furigana = fs::read_to_string(root.join("dictionaries/JmdictFurigana.txt"))
        .expect("JmdictFurigana.txt");
    init_furigana_dict(&furigana).expect("failed to init furigana dictionary");
    true
}

fn normalize_gloss(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch.to_lowercase().next().unwrap_or(ch)),
            _ => {},
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn readings(word: &str) -> HashSet<String> {
    get_furigana_dict()
        .map(|store| {
            store
                .lookup_word(word)
                .into_iter()
                .map(|entry: FuriganaEntry| entry.reading)
                .collect()
        })
        .unwrap_or_default()
}

fn kanji_of(word: &str) -> String {
    word.chars()
        .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
        .collect()
}

fn orthographic_link(variant: &str, canonical: &str) -> bool {
    let a = readings(variant);
    !a.is_empty() && !a.is_disjoint(&readings(canonical))
        || kanji_of(variant) == kanji_of(canonical)
}

fn whole_gloss_match(variant: &str, canonical: &str) -> bool {
    let a: HashSet<String> = get_translations(variant, &NativeLanguage::English)
        .unwrap_or_default()
        .iter()
        .map(|text| normalize_gloss(text))
        .collect();
    let b: HashSet<String> = get_translations(canonical, &NativeLanguage::English)
        .unwrap_or_default()
        .iter()
        .map(|text| normalize_gloss(text))
        .collect();
    !a.is_empty() && !a.is_disjoint(&b)
}

fn maps_to_other_card(surface: &str) -> bool {
    let result = origa::domain::VocabularyCard::from_text(surface, &NativeLanguage::English);
    result.cards.len() == 1 && result.cards[0].word().text() != surface
}

fn accepted(variant: &str) -> Option<String> {
    let result = origa::domain::VocabularyCard::from_text(variant, &NativeLanguage::English);
    if result.cards.len() != 1 {
        return None;
    }
    let canonical = result.cards[0].word().text().to_string();
    if canonical == variant || AUDIT.contains(&variant) {
        return None;
    }
    let recheck = origa::domain::VocabularyCard::from_text(&canonical, &NativeLanguage::English);
    if recheck.cards.len() != 1 || recheck.cards[0].word().text() != canonical {
        return None;
    }
    if !FORM_VARIANTS.contains(&variant) {
        let tokens = tokenize_text(variant).ok()?;
        if tokens.len() != 1
            || !tokens[0].part_of_speech().is_vocabulary_word()
            || tokens[0].orthographic_base_form() != canonical
        {
            return None;
        }
    }
    let pair = (variant, canonical.as_str());
    if VERDICTS.contains(&pair) {
        return Some(canonical);
    }
    if FORM_VARIANTS.contains(&variant) {
        return Some(canonical);
    }
    if !orthographic_link(variant, &canonical) || !whole_gloss_match(variant, &canonical) {
        return None;
    }
    Some(canonical)
}

const FORM_VARIANTS: [&str; 3] = ["たべる", "たべました", "食べました"];

/// Raw corpus view for the pair rules: the app store is not used here so
/// the contract stays independent of loader details.
struct CorpusIndex {
    glosses: HashMap<String, Vec<String>>,
    readings: HashMap<String, HashSet<String>>,
    kun_readings: HashMap<String, Vec<String>>,
}

fn load_index(root: &Path) -> CorpusIndex {
    let mut glosses = HashMap::new();
    for n in 1..=11 {
        let text = fs::read_to_string(root.join(format!("dictionary/chunk_{n:02}.json")))
            .unwrap_or_else(|e| panic!("chunk_{n:02}.json: {e}"));
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let chunk: HashMap<String, serde_json::Value> =
            serde_json::from_str(text).unwrap_or_else(|e| panic!("chunk_{n:02}.json: {e}"));
        for (word, entry) in chunk {
            let list = entry
                .pointer("/en/t")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            glosses.insert(word, list);
        }
    }

    let mut readings: HashMap<String, HashSet<String>> = HashMap::new();
    let furigana = fs::read_to_string(root.join("dictionaries/JmdictFurigana.txt"))
        .expect("JmdictFurigana.txt");
    for line in furigana.lines() {
        let mut fields = line.split('|');
        let Some(word) = fields.next() else { continue };
        let Some(reading) = fields.next() else {
            continue;
        };
        if word.is_empty() || reading.is_empty() {
            continue;
        }
        readings
            .entry(word.to_string())
            .or_default()
            .insert(reading.to_string());
    }

    let mut kun_readings = HashMap::new();
    let kanji_json = fs::read_to_string(root.join("dictionary/kanji.json")).expect("kanji.json");
    let kanji: serde_json::Value =
        serde_json::from_str(&kanji_json).unwrap_or_else(|e| panic!("kanji.json: {e}"));
    for entry in kanji["kanji"].as_array().expect("kanji array") {
        let Some(surface) = entry["kanji"].as_str() else {
            continue;
        };
        let readings = entry["kun_readings"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        kun_readings.insert(surface.to_string(), readings);
    }

    CorpusIndex {
        glosses,
        readings,
        kun_readings,
    }
}

impl CorpusIndex {
    fn glosses_of(&self, word: &str) -> Vec<String> {
        self.glosses
            .get(word)
            .map(|list| list.iter().map(|text| normalize_gloss(text)).collect())
            .unwrap_or_default()
    }

    fn gloss_set(&self, word: &str) -> HashSet<String> {
        self.glosses_of(word).into_iter().collect()
    }

    fn is_key(&self, word: &str) -> bool {
        self.glosses.contains_key(word)
    }

    fn readings_of(&self, word: &str) -> HashSet<String> {
        self.readings.get(word).cloned().unwrap_or_default()
    }

    fn is_single_kanji_key(&self, word: &str) -> bool {
        word.chars().count() == 1 && !kanji_of(word).is_empty()
    }

    fn reads_as_kun_stem(&self, base: &str, iform: &str) -> bool {
        let Some(kun) = self.kun_readings.get(base) else {
            return false;
        };
        let readings = self.readings_of(iform);
        kun.iter().any(|reading| {
            let stem = reading.split('.').next().unwrap_or(reading);
            if stem.is_empty() {
                return false;
            }
            let mut shortened = stem.to_string();
            shortened.pop();
            readings.contains(stem)
                || readings.contains(&format!("{stem}い"))
                || readings.contains(&format!("{shortened}い"))
        })
    }

    /// Group B gate: one of the first three base glosses repeats verbatim
    /// among the glosses of the い-form.
    fn gloss_gate_whole(&self, base: &str, iform: &str) -> bool {
        let first: Vec<String> = self.glosses_of(base).into_iter().take(3).collect();
        let iform_glosses = self.gloss_set(iform);
        first.iter().any(|gloss| iform_glosses.contains(gloss))
    }

    /// Group T gate: word-level comparison, first three base glosses
    /// against all glosses of the い-form, service words filtered.
    fn gloss_gate_words(&self, base: &str, iform: &str) -> bool {
        let first: Vec<String> = self.glosses_of(base).into_iter().take(3).collect();
        gloss_words(&first)
            .iter()
            .any(|word| gloss_words(&self.glosses_of(iform)).contains(word))
    }
}

fn gloss_words(glosses: &[String]) -> HashSet<String> {
    let mut out = HashSet::new();
    for gloss in glosses {
        let mut word = String::new();
        for ch in gloss.chars().chain(std::iter::once(' ')) {
            if ch.is_ascii_alphabetic() {
                word.push(ch);
                continue;
            }
            if word.len() >= 3 && !GLOSS_STOP_WORDS.contains(&word.as_str()) {
                out.insert(word.clone());
            }
            word.clear();
        }
    }
    out
}

fn is_curated_exception(pair: (&str, &str)) -> bool {
    CURATED_EXCEPTIONS.contains(&pair)
}

fn is_reversal(pair: (&str, &str)) -> bool {
    REVERSALS
        .iter()
        .any(|(iform, base)| *iform == pair.1 && *base == pair.0)
}

fn strip_iform(word: &str) -> Option<&str> {
    word.strip_suffix('い').filter(|base| !base.is_empty())
}

/// Pairs of rules A, B, T and R, plus the curated 難い row.
fn derived_pair_aliases(index: &CorpusIndex) -> BTreeSet<(String, String)> {
    let mut candidates: Vec<(String, String)> = index
        .glosses
        .keys()
        .filter_map(|word| {
            let base = strip_iform(word)?;
            if word.chars().count() < 2 || !index.is_key(base) || kanji_of(base).is_empty() {
                return None;
            }
            if index.gloss_set(word).is_disjoint(&index.gloss_set(base)) {
                return None;
            }
            Some((base.to_string(), word.clone()))
        })
        .collect();
    candidates.sort();
    assert_eq!(candidates.len(), EXPECTED_CLASS, "い-form pair class");

    let (mut group_a, mut group_b, mut group_c) = (Vec::new(), Vec::new(), Vec::new());
    for (base, iform) in candidates {
        let base_readings = index.readings_of(&base);
        let iform_readings = index.readings_of(&iform);
        if !base_readings.is_disjoint(&iform_readings) {
            group_a.push((base, iform));
        } else if base_readings
            .iter()
            .any(|reading| iform_readings.contains(&format!("{reading}い")))
        {
            group_b.push((base, iform));
        } else {
            group_c.push((base, iform));
        }
    }
    assert_eq!(
        (group_a.len(), group_b.len(), group_c.len()),
        (EXPECTED_GROUP_A, EXPECTED_GROUP_B, EXPECTED_GROUP_C),
        "A/B/C split"
    );

    let (b_gate, b_fail): (Vec<_>, Vec<_>) = group_b
        .into_iter()
        .partition(|(base, iform)| index.gloss_gate_whole(base, iform));
    assert_eq!(b_gate.len(), EXPECTED_B_GATE, "group B gloss gate");

    let mut pool: Vec<(String, String)> = group_c
        .into_iter()
        .chain(b_fail)
        .filter(|(base, _)| index.is_single_kanji_key(base))
        .collect();
    pool.sort();
    pool.dedup();
    assert_eq!(pool.len(), EXPECTED_T_POOL, "group T pool");

    let group_t: Vec<(String, String)> = pool
        .into_iter()
        .filter(|(base, iform)| index.gloss_gate_words(base, iform))
        .collect();
    assert_eq!(group_t.len(), EXPECTED_T, "group T gloss gate");

    let mut aliases: BTreeSet<(String, String)> = group_a
        .into_iter()
        .chain(b_gate)
        .filter(|(base, iform)| {
            !is_curated_exception((base.as_str(), iform.as_str()))
                && !is_reversal((base.as_str(), iform.as_str()))
                && (base.as_str(), iform.as_str()) != ROUTED_TO_R
        })
        .collect();
    let ab_count = aliases.len();
    assert_eq!(ab_count, 121, "groups A and B");
    for (iform, base) in REVERSALS {
        assert!(
            aliases.insert((iform.to_string(), base.to_string())),
            "reversal {iform}/{base}"
        );
    }
    aliases.extend(group_t);

    let mut families: HashSet<(String, String)> = HashSet::new();
    for (variant, canonical) in &aliases {
        let (left, right) = if variant < canonical {
            (variant.clone(), canonical.clone())
        } else {
            (canonical.clone(), variant.clone())
        };
        families.insert((left, right));
    }

    let mut r_pool: Vec<(String, String)> = index
        .glosses
        .keys()
        .filter_map(|iform| {
            let base = strip_iform(iform)?;
            if !index.is_key(base)
                || !index.is_single_kanji_key(base)
                || !index.reads_as_kun_stem(base, iform)
            {
                return None;
            }
            Some((base.to_string(), iform.clone()))
        })
        .collect();
    r_pool.sort();
    assert_eq!(r_pool.len(), EXPECTED_R_POOL, "group R pool");

    let remaining: Vec<(String, String)> = r_pool
        .into_iter()
        .filter(|(base, iform)| {
            let family = if base < iform {
                (base.clone(), iform.clone())
            } else {
                (iform.clone(), base.clone())
            };
            !families.contains(&family)
        })
        .collect();
    assert_eq!(remaining.len(), EXPECTED_R_REMAINING, "group R rest");

    let r_rows: Vec<(String, String)> = remaining
        .into_iter()
        .filter(|(base, iform)| !is_curated_exception((base.as_str(), iform.as_str())))
        .collect();
    assert_eq!(
        r_rows.len(),
        EXPECTED_R_REMAINING - CURATED_R_EXCLUDED,
        "group R rows"
    );
    aliases.extend(r_rows);
    aliases.insert((CURATED_R_ROW.0.to_string(), CURATED_R_ROW.1.to_string()));
    aliases
}

/// Six R exceptions: four of the rule plus 長 and 行, which the T gate
/// rejects; 兄い/兄 is already in the table as a reversal.
const CURATED_R_EXCLUDED: usize = 6;

fn derived_tokenizer_aliases() -> (BTreeSet<(String, String)>, BTreeSet<String>) {
    let mut universe: BTreeSet<String> = BTreeSet::new();
    for kanji in get_all_kanji() {
        if let Ok(info) = get_kanji_info(&kanji.to_string()) {
            universe.extend(info.popular_words().iter().cloned());
        }
    }
    universe.extend(FORM_VARIANTS.iter().map(|word| word.to_string()));

    let mut aliases = BTreeSet::new();
    let mut candidates = BTreeSet::new();
    for surface in &universe {
        match accepted(surface) {
            Some(canonical) => {
                aliases.insert((surface.clone(), canonical));
            },
            None if maps_to_other_card(surface) => {
                candidates.insert(surface.clone());
            },
            None => {},
        }
    }
    (aliases, candidates)
}

#[test]
fn word_identity_table_matches_the_corpus() {
    let root = origa::corpus::cdn_dir();
    if corpus_drifted(&root) || !init_corpus(&root) {
        return;
    }

    let (actual_aliases, actual_candidates): (BTreeSet<_>, BTreeSet<_>) = {
        let aliases = origa::domain::WORD_ALIASES
            .iter()
            .map(|(a, c)| (a.to_string(), c.to_string()))
            .collect();
        let candidates = origa::domain::WORD_CANDIDATES
            .iter()
            .map(|word| word.to_string())
            .collect();
        (aliases, candidates)
    };
    assert_eq!(
        actual_aliases.len(),
        EXPECTED_ALIASES,
        "checked alias table"
    );

    let (tokenizer_aliases, expected_candidates) = derived_tokenizer_aliases();
    assert_eq!(
        tokenizer_aliases.len(),
        53,
        "tokenizer alias rule (#1759) count"
    );

    let index = load_index(&root);
    let pair_aliases = derived_pair_aliases(&index);

    let mut expected_aliases = tokenizer_aliases;
    for pair in &pair_aliases {
        assert!(
            expected_aliases.insert(pair.clone()),
            "pair {} / {} is derived twice",
            pair.0,
            pair.1
        );
    }
    assert_eq!(
        expected_aliases.len(),
        EXPECTED_ALIASES,
        "derived table size"
    );

    if std::env::var("WORD_ALIASES_PRINT").is_ok_and(|value| !value.is_empty()) {
        for (variant, canonical) in &expected_aliases {
            println!("    (\"{variant}\", \"{canonical}\"),");
        }
        println!("// WORD_CANDIDATES");
        for candidate in &expected_candidates {
            println!("    \"{candidate}\",");
        }
    }

    assert_eq!(actual_aliases, expected_aliases, "checked alias table");
    assert_eq!(
        actual_candidates, expected_candidates,
        "unresolved candidate list"
    );
}

#[test]
fn curated_exceptions_stay_apart_and_reversals_merge() {
    for (variant, canonical) in CURATED_EXCEPTIONS {
        assert_ne!(
            origa::domain::word_key(variant),
            origa::domain::word_key(canonical),
            "{variant} and {canonical} must stay apart"
        );
    }
    for (variant, canonical) in REVERSALS {
        assert_eq!(
            origa::domain::word_key(variant).as_str(),
            canonical,
            "{variant} must resolve to {canonical}"
        );
    }
    assert_eq!(
        origa::domain::word_key(CURATED_R_ROW.0).as_str(),
        CURATED_R_ROW.1,
        "curated R row"
    );
}

#[test]
fn alias_table_has_no_chains() {
    let variants: HashSet<&str> = origa::domain::WORD_ALIASES
        .iter()
        .map(|(variant, _)| *variant)
        .collect();
    for (variant, canonical) in origa::domain::WORD_ALIASES {
        let key = origa::domain::word_key(canonical);
        assert_eq!(
            key.as_str(),
            *canonical,
            "canonical {canonical} must be a fixed point"
        );
        assert!(
            !variants.contains(canonical),
            "canonical {canonical} of {variant} is itself a variant"
        );
    }
}
