use crate::corpus::real_dictionaries_or_skip;
use crate::dictionary::kanji::{get_all_kanji, get_kanji_list};
use crate::domain::JapaneseLevel;

#[test]
fn real_dictionaries_kanji_corpus_is_not_replaced_by_fixture() {
    // Arrange
    real_dictionaries_or_skip!();

    // Act
    let count = get_all_kanji().len();

    // Assert
    assert!(
        count > 1,
        "Kanji dictionary was replaced by a test fixture: expected corpus entries, got {count}"
    );
    assert!(
        !get_kanji_list(&JapaneseLevel::N3).is_empty(),
        "Kanji dictionary was replaced by a test fixture: N3 has no kanji"
    );
}
