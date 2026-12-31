//! Pin gate for the kanji structure corpus `dictionary/kanji_ids.json`
//! (uwuwu #3447), the same contract as the grammar pin keeps for
//! `grammar_v3.json`: locally a drift prints `[skip]`, in CI it fails with
//! the seen and the expected hash. On the pinned data the gate checks the
//! facts the kanji mechanics rely on: coverage, the look-alike example of
//! the task (持 待 特 時), and that a leaf has no structure. How many
//! kanji get a constructor is a property of the JP font (the builder
//! drops records with a tile the font cannot draw), reported by
//! `scripts/build_kanji_ids.py`, not gated here.

use std::fs;
use std::path::PathBuf;

use origa::corpus::{cdn_dir, corpus_available, corpus_pin_matches};
use origa::dictionary::kanji::{KanjiData, get_all_kanji, init_kanji, is_kanji_loaded};
use origa::dictionary::kanji_structure::{
    IdsNode, init_kanji_structures, kanji_structure, parse_ids,
};
use origa::domain::{component_leaves, distinguishing, neighbours, shared_ratio};

const REL_PATH: &str = "dictionary/kanji_ids.json";
const PIN: &str = include_str!("fixtures/cdn_kanji_ids.sha256");

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Loads `kanji.json` and `kanji_ids.json` from the corpus, or `None` when
/// a file is absent or unreadable (CI fails loud inside `corpus_available`).
fn load_or_skip() -> Option<PathBuf> {
    let root = cdn_dir();
    let kanji_path = root.join("dictionary").join("kanji.json");
    let ids_path = root.join(REL_PATH);
    if !corpus_available("kanji dictionary", &kanji_path)
        || !corpus_available("kanji structures", &ids_path)
    {
        return None;
    }
    let (Ok(kanji_json), Ok(ids_json)) = (
        fs::read_to_string(&kanji_path),
        fs::read_to_string(&ids_path),
    ) else {
        return None;
    };
    if !is_kanji_loaded() && init_kanji(KanjiData { kanji_json }).is_err() {
        return None;
    }
    init_kanji_structures(&ids_json).ok()?;
    Some(ids_path)
}

fn structure(ids: &str) -> IdsNode {
    parse_ids(ids).unwrap_or_else(|| panic!("the expected sequence {ids} must parse"))
}

#[test]
fn kanji_ids_corpus_matches_the_pin_and_carries_the_task_facts() {
    let Some(path) = load_or_skip() else {
        return;
    };

    // Arrange: the pin gate runs before the facts — a drifted corpus is a
    // deploy window, not a regression.
    let Ok(bytes) = fs::read(&path) else {
        return;
    };
    let seen = sha256_hex(&bytes);
    let pinned = PIN.split_whitespace().next().unwrap_or("");
    if seen != pinned && !corpus_pin_matches("kanji structures", &path, &seen, pinned) {
        eprintln!(
            "[skip] corpus drift: seen {seen}, expected {pinned}; bump the pin in the fixtures PR"
        );
        return;
    }

    // Act + Assert: every written record parses on the client and carries
    // drawable tiles; the constructor class is a ratchet floor, not the
    // 95 % data floor — 1681 of 2135 kanji after review round 1 (the
    // rest have a component no Noto CJK face draws, or a stroke-only
    // record, and get a two-step review).
    let all = get_all_kanji();
    let raw: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("kanji_ids.json exists"))
            .expect("kanji_ids.json parses");
    let records = raw["ids"].as_object().expect("ids object").len();
    assert!(
        records * 100 >= all.len() * 78,
        "constructor class {records}/{} fell below the 78 % floor",
        all.len()
    );
    let with_structure = all
        .iter()
        .filter(|k| kanji_structure(**k).is_some())
        .count();
    assert_eq!(
        with_structure, records,
        "every record must parse on the client"
    );

    // 持 = ⿰扌寺 and 待 = ⿰彳寺: the pair differs in 扌 vs 彳.
    assert_eq!(kanji_structure('持'), Some(&structure("⿰扌寺")));
    assert_eq!(kanji_structure('待'), Some(&structure("⿰彳寺")));
    assert_eq!(
        distinguishing('持', '待'),
        Some((vec!["扌".to_string()], vec!["彳".to_string()]))
    );
    assert_eq!(component_leaves('持'), vec!['扌', '寺']);
    let near = neighbours('持', 24);
    for look_alike in "待特時".chars() {
        assert!(
            near.contains(&look_alike),
            "{look_alike} is a neighbour of 持: {near:?}"
        );
    }
    assert!(
        shared_ratio('持', '待') >= 0.5,
        "too alike for one acquaintance hand"
    );

    // 一 is a leaf: no record, no constructor step. 言 has a component
    // no Noto CJK face carries (𠄠, SIP): the builder dropped it.
    assert_eq!(kanji_structure('一'), None);
    assert_eq!(
        kanji_structure('言'),
        None,
        "a record with an undrawable tile is not written"
    );
}
