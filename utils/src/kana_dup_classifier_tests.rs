#![allow(clippy::unwrap_used, clippy::expect_used)]
use super::*;
use serde_json::json;

// Test code: unwrap/expect are the assertion language of tests.
#[allow(clippy::unwrap_used, clippy::expect_used)]
fn entry(ru: &[&str], en: &[&str]) -> Value {
    json!({"ru": {"t": ru}, "en": {"t": en}})
}

#[allow(clippy::unwrap_used, clippy::expect_used)]
fn dict(pairs: Vec<(&str, Value)>) -> HashMap<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn index_for(keys: &[&str], furigana: &[(&str, &str)]) -> ReadingIndex {
    let key_set: HashSet<String> = keys.iter().map(|k| k.to_string()).collect();
    let pairs: Vec<(String, String)> = furigana
        .iter()
        .map(|(s, r)| (s.to_string(), r.to_string()))
        .collect();
    build_reading_index(&key_set, &pairs, &[])
}

#[test]
fn kana_candidate_covering_one_kanji_entry_is_rejected_as_k3() {
    // Arrange
    let dictionary = dict(vec![
        ("中", entry(&["внутри", "середина"], &["inside", "middle"])),
        ("ナカ", entry(&["середина"], &["middle"])),
    ]);
    let index = index_for(&["中", "ナカ"], &[("中", "なか")]);

    // Act
    let report = classify_candidate("ナカ", &dictionary["ナカ"], &dictionary, &index);

    // Assert
    assert_eq!(report.verdict, Verdict::Reject);
    assert_eq!(report.class.as_deref(), Some("K3"));
    assert_eq!(report.best, 1.0);
    assert_eq!(report.pairs.len(), 1);
    assert_eq!(report.pairs[0].key, "中");
    assert_eq!(report.pairs[0].source, ReadingSource::Furigana);
}

#[test]
fn kana_candidate_split_over_two_kanji_entries_is_rejected_as_k1() {
    // Arrange: はな glosses split between 花 (flower) and 鼻 (nose).
    let dictionary = dict(vec![
        ("はな", entry(&["цветок", "нос", "горец", "красавец"], &[])),
        ("花", entry(&["цветок", "красавец"], &[])),
        ("鼻", entry(&["нос", "горец"], &[])),
    ]);
    let index = index_for(&["はな", "花", "鼻"], &[("花", "はな"), ("鼻", "はな")]);

    // Act
    let report = classify_candidate("はな", &dictionary["はな"], &dictionary, &index);

    // Assert
    assert_eq!(report.verdict, Verdict::Reject);
    assert_eq!(report.class.as_deref(), Some("K1"));
    assert!((report.best - 0.5).abs() < 1e-9);
    assert_eq!(report.union, 1.0);
    assert_eq!(report.pairs.len(), 2);
}

#[test]
fn gloss_head_match_counts_when_full_glosses_differ() {
    // Arrange: heads match (вкус) while the full strings differ.
    let dictionary = dict(vec![
        ("味", entry(&["вкус (еды)"], &["taste"])),
        ("あじ", entry(&["вкус"], &[])),
    ]);
    let index = index_for(&["味", "あじ"], &[("味", "あじ")]);

    // Act
    let report = classify_candidate("あじ", &dictionary["あじ"], &dictionary, &index);

    // Assert
    assert_eq!(report.verdict, Verdict::Reject);
    assert_eq!(report.best, 1.0);
}

#[test]
fn borderline_band_passes_with_warning() {
    // Arrange: best 0.6 lands in the [0.5, 0.8) band.
    let dictionary = dict(vec![
        ("大きい", entry(&["большой", "старший", "важный"], &[])),
        (
            "おおきい",
            entry(&["большой", "огромный", "старший", "важный", "более"], &[]),
        ),
    ]);
    let index = index_for(&["大きい", "おおきい"], &[("大きい", "おおきい")]);

    // Act
    let report = classify_candidate("おおきい", &dictionary["おおきい"], &dictionary, &index);

    // Assert
    assert_eq!(report.verdict, Verdict::AcceptWarn);
    assert_eq!(report.class.as_deref(), Some("K0a"));
    assert!((report.best - 0.6).abs() < 1e-9);
}

#[test]
fn kana_candidate_without_kanji_pair_passes_as_k2() {
    // Arrange
    let dictionary = dict(vec![("あっさり", entry(&["легко"], &[]))]);
    let index = index_for(&["あっさり"], &[]);

    // Act
    let report = classify_candidate("あっさり", &dictionary["あっさり"], &dictionary, &index);

    // Assert
    assert_eq!(report.verdict, Verdict::Accept);
    assert_eq!(report.class.as_deref(), Some("K2"));
    assert!(report.pairs.is_empty());
}

#[test]
fn non_kana_candidate_passes_without_rule() {
    // Arrange
    let dictionary = dict(vec![("中", entry(&["середина"], &[]))]);
    let index = index_for(&["中"], &[("中", "なか")]);

    // Act
    let report = classify_candidate("中", &dictionary["中"], &dictionary, &index);

    // Assert
    assert_eq!(report.verdict, Verdict::Accept);
    assert_eq!(report.class, None);
}

#[test]
fn candidate_without_glosses_passes_with_named_reason() {
    // Arrange
    let dictionary = dict(vec![
        ("中", entry(&["середина"], &[])),
        ("ナカ", json!({"ru": {"t": []}})),
    ]);
    let index = index_for(&["中", "ナカ"], &[("中", "なか")]);

    // Act
    let report = classify_candidate("ナカ", &dictionary["ナカ"], &dictionary, &index);

    // Assert
    assert_eq!(report.verdict, Verdict::Accept);
    assert_eq!(report.class.as_deref(), Some("K0"));
    assert_eq!(report.reason.as_deref(), Some("no-glosses"));
}

#[test]
fn sudachi_single_proper_token_gives_normalized_reading() {
    // Arrange
    let tokens = vec![SudachiTokenView {
        orthographic_base_form: "大分".to_string(),
        phonological_base_form: "オオイタ".to_string(),
        is_proper_noun: true,
    }];

    // Act
    let reading = sudachi_reading_for_key("大分", &tokens);

    // Assert
    assert_eq!(reading.as_deref(), Some("おおいた"));
}

#[test]
fn sudachi_two_tokens_give_no_reading() {
    // Arrange: split_compound_proper_nouns shape (prefix + suffix).
    let tokens = vec![
        SudachiTokenView {
            orthographic_base_form: "水".to_string(),
            phonological_base_form: "ミズ".to_string(),
            is_proper_noun: true,
        },
        SudachiTokenView {
            orthographic_base_form: "なし".to_string(),
            phonological_base_form: "ナシ".to_string(),
            is_proper_noun: false,
        },
    ];

    // Act + Assert
    assert_eq!(sudachi_reading_for_key("水なし", &tokens), None);
}

#[test]
fn sudachi_non_proper_single_token_gives_no_reading() {
    // Arrange
    let tokens = vec![SudachiTokenView {
        orthographic_base_form: "食べる".to_string(),
        phonological_base_form: "タベル".to_string(),
        is_proper_noun: false,
    }];

    // Act + Assert
    assert_eq!(sudachi_reading_for_key("食べる", &tokens), None);
}

#[test]
fn kata_to_hira_and_gloss_head_match_audit_script() {
    assert_eq!(kata_to_hira("オオイタ"), "おおいた");
    assert_eq!(kata_to_hira("ヵヶ"), "ゕゖ");
    assert_eq!(gloss_head("вкус (еды)"), "вкус");
    assert_eq!(gloss_head("123 abc-def"), "123");
    assert_eq!(gloss_head("!!!"), "!!!");
}
