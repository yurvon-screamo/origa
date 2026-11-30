use super::{WritingPart, is_one_writing_list};
use crate::use_cases::writing_forms::forms_from_readings;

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
    let accepted = is_one_writing_list(&parts, "書く", true, &forms);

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
    let without_second_reading = is_one_writing_list(&parts, "入る", true, &single);
    let with_second_reading = is_one_writing_list(&parts, "入る", true, &multiple);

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
    let accepted = is_one_writing_list(&parts, "書く", true, &forms);

    // Assert
    assert!(!accepted);
}

#[test]
fn a_non_verb_uses_only_the_primary_reading() {
    // Arrange
    let parts = [part("はな", false), part("はな", true)];
    let forms = forms(&["はな"], false);

    // Act
    let accepted = is_one_writing_list(&parts, "花", false, &forms);

    // Assert
    assert!(accepted);
}

#[test]
fn a_list_without_a_kanji_part_is_rejected() {
    // Arrange
    let parts = [part("かく", false), part("かいた", false)];
    let forms = forms(&["かく"], true);

    // Act
    let accepted = is_one_writing_list(&parts, "書く", true, &forms);

    // Assert
    assert!(!accepted);
}

#[test]
fn a_single_part_is_not_a_list() {
    // Arrange
    let parts = [part("書く", true)];
    let forms = forms(&["かく"], true);

    // Act
    let accepted = is_one_writing_list(&parts, "書く", true, &forms);

    // Assert
    assert!(!accepted);
}
