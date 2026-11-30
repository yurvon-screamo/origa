use super::{WritingPart, is_one_writing_list, is_punctuated_writing_list};
use crate::corpus::real_dictionaries_or_skip;
use crate::use_cases::writing_forms::forms_from_readings;
use rstest::rstest;

fn part(reading: &str, has_kanji: bool) -> WritingPart {
    WritingPart {
        reading: reading.to_string(),
        has_kanji,
    }
}

fn forms(readings: &[&str], is_verb: bool) -> Vec<String> {
    let readings: Vec<String> = readings.iter().map(|reading| reading.to_string()).collect();
    forms_from_readings(&readings, is_verb)
}

#[test]
fn one_lemma_with_one_reading_accepts_writing_and_inflection() {
    // Arrange
    let parts = [
        part("かく", false),
        part("かく", true),
        part("かいた", false),
    ];
    let forms = forms(&["かく"], true);

    // Act
    let accepted = is_one_writing_list(&parts, "書く", &forms);

    // Assert
    assert!(accepted);
}

#[test]
fn multiple_lemma_readings_cover_the_production_inflection() {
    // Arrange — 入る has both いる and はいる in the furigana dictionary.
    let parts = [
        part("はいる", false),
        part("はいる", true),
        part("はいって", false),
    ];
    let single = forms(&["いる"], true);
    let multiple = forms(&["いる", "はいる"], true);

    // Act
    let without_second_reading = is_one_writing_list(&parts, "入る", &single);
    let with_second_reading = is_one_writing_list(&parts, "入る", &multiple);

    // Assert
    assert!(!without_second_reading);
    assert!(with_second_reading);
}

#[test]
fn a_form_of_another_lemma_is_rejected() {
    // Arrange — かしました is a form of 貸す, not of 書く.
    let parts = [
        part("かく", false),
        part("かいた", true),
        part("かしました", false),
    ];
    let forms = forms(&["かく"], true);

    // Act
    let accepted = is_one_writing_list(&parts, "書く", &forms);

    // Assert
    assert!(!accepted);
}

#[test]
fn a_non_verb_accepts_its_primary_reading() {
    // Arrange
    let parts = [part("はな", false), part("はな", true)];
    let forms = forms(&["はな"], false);

    // Act
    let accepted = is_one_writing_list(&parts, "花", &forms);

    // Assert
    assert!(accepted);
}

#[test]
fn a_non_verb_rejects_an_inflection_of_its_reading() {
    // Arrange — ふく inflects as a verb, but a non-verb must not inherit
    // those forms just because the reading is the same.
    let parts = [
        part("ふく", false),
        part("ふく", true),
        part("ふいた", false),
    ];
    let noun_forms = forms(&["ふく"], false);
    let verb_forms = forms(&["ふく"], true);

    // Act
    let as_noun = is_one_writing_list(&parts, "吹く", &noun_forms);
    let as_verb = is_one_writing_list(&parts, "吹く", &verb_forms);

    // Assert
    assert!(!as_noun);
    assert!(as_verb);
}

#[rstest]
#[case::fullwidth_comma("はな，花")]
#[case::fullwidth_period("はな．花")]
#[case::corner_quotes("『はな』 『花』")]
#[case::double_quotes("\"はな\" \"花\"")]
#[case::single_quotes("'はな' '花'")]
#[case::period_ascii("かく. 書く. かいた")]
#[case::trailing_period_ascii("かく 書く かいた.")]
#[case::nomu("のむ、飲む、のんで")]
#[case::taberu("たべる、食べる、たべました")]
#[case::taberu_te("たべる、食べる、たべて")]
#[case::open_gate_without_anchor("かく、書いた、かきました")]
fn punctuation_gate_opens_on_writing_list(#[case] input: &str) {
    real_dictionaries_or_skip!();

    // Act + Assert — the predicate is the gate, not the analysis dedup.
    assert!(is_punctuated_writing_list(input), "gate closed on {input}");
}

#[rstest]
#[case::two_lemmas("花、鳥")]
#[case::two_similar_verbs("見る、見える")]
#[case::nakaguro("はな・花")]
#[case::katakana_part("かく、カク")]
#[case::foreign_form("かく、書いた、かしました")]
#[case::sentence("いえいえ。気をつけて行ってきて下さいね")]
fn punctuation_gate_stays_closed_on_non_list(#[case] input: &str) {
    real_dictionaries_or_skip!();

    // Act + Assert — no collapse path may start here.
    assert!(!is_punctuated_writing_list(input), "gate opened on {input}");
}

#[test]
fn a_list_without_a_kanji_part_is_rejected() {
    // Arrange
    let parts = [part("かく", false), part("かいた", false)];
    let forms = forms(&["かく"], true);

    // Act
    let accepted = is_one_writing_list(&parts, "書く", &forms);

    // Assert
    assert!(!accepted);
}

#[test]
fn a_single_part_is_not_a_list() {
    // Arrange
    let parts = [part("書く", true)];
    let forms = forms(&["かく"], true);

    // Act
    let accepted = is_one_writing_list(&parts, "書く", &forms);

    // Assert
    assert!(!accepted);
}
