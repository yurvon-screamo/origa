//! Contract for the checked word key (uwuwu#1759).
//!
//! Re-derives the frozen alias table from the canonical CDN corpus and
//! compares it with the committed source; rebuild procedure — in the repo
//! AGENTS.md, «CDN / S3». Corpus
//! drift from the committed pin is a `[skip]` with a marker locally, not a
//! red test on a foreign PR; in CI the same drift and corpus absence fail
//! loudly because the artifact supplies both (ADR-080 / ADR-083).

use std::collections::{BTreeSet, HashSet};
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

#[test]
fn word_identity_table_matches_the_corpus() {
    let root = origa::corpus::cdn_dir();
    if corpus_drifted(&root) || !init_corpus(&root) {
        return;
    }

    let mut universe: BTreeSet<String> = BTreeSet::new();
    for kanji in get_all_kanji() {
        if let Ok(info) = get_kanji_info(&kanji.to_string()) {
            universe.extend(info.popular_words().iter().cloned());
        }
    }
    universe.extend(FORM_VARIANTS.iter().map(|word| word.to_string()));

    let mut expected_aliases = BTreeSet::new();
    let mut expected_candidates = BTreeSet::new();
    for surface in &universe {
        match accepted(surface) {
            Some(canonical) => {
                expected_aliases.insert((surface.clone(), canonical));
            },
            None if maps_to_other_card(surface) => {
                expected_candidates.insert(surface.clone());
            },
            None => {},
        }
    }

    let actual_aliases: BTreeSet<(String, String)> = origa::domain::WORD_ALIASES
        .iter()
        .map(|(a, c)| (a.to_string(), c.to_string()))
        .collect();
    let actual_candidates: BTreeSet<String> = origa::domain::WORD_CANDIDATES
        .iter()
        .map(|word| word.to_string())
        .collect();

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
