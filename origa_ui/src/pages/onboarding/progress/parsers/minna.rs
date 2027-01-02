//! Minna no Nihongo parsing: the lesson number from the title or the
//! `minna_n{level}_{n}` id, and the level from the id.

use origa::domain::JapaneseLevel;

use super::{extract_number_from_text, number_after_any_prefix};

const ID_PREFIXES: &[&str] = &["minna_n5_", "minna_n4_", "minna_n3_", "minna_n2_"];

pub fn parse_minna_lesson(title: &str) -> Option<usize> {
    // Try Russian format "Урок X"
    if let Some(num) = extract_number_from_text(title, "Урок ", "") {
        return Some(num);
    }

    // Try English format "Lesson X"
    if let Some(num) = extract_number_from_text(title, "Lesson ", "") {
        return Some(num);
    }

    // Try ID format "minna_n{level}_X"
    if let Some(num) = number_after_any_prefix(title, ID_PREFIXES) {
        return Some(num);
    }

    tracing::warn!("Failed to parse Minna lesson number from title: {}", title);
    None
}

pub fn minna_level_from_id(id: &str) -> Option<JapaneseLevel> {
    let level = id.strip_prefix("minna_")?.split('_').next()?;
    match level {
        "n5" => Some(JapaneseLevel::N5),
        "n4" => Some(JapaneseLevel::N4),
        "n3" => Some(JapaneseLevel::N3),
        "n2" => Some(JapaneseLevel::N2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("Minna no Nihongo N5 Урок 1", Some(1))]
    #[case("minna_n5_1", Some(1))]
    #[case("minna_n4_26", Some(26))]
    #[case("Minna no Nihongo N5 Lesson 5", Some(5))]
    #[case("minna_n5_50", Some(50))]
    #[case("minna_n4_1", Some(1))]
    #[case("minna_n3_1", Some(1))]
    #[case("minna_n2_15", Some(15))]
    #[case("Invalid title", None)]
    #[case("minna without number", None)]
    fn test_parse_minna_lesson(#[case] title: &str, #[case] expected: Option<usize>) {
        assert_eq!(parse_minna_lesson(title), expected);
    }

    #[rstest]
    #[case("minna_n5_1", Some(JapaneseLevel::N5))]
    #[case("minna_n4_26", Some(JapaneseLevel::N4))]
    #[case("minna_n3_1", Some(JapaneseLevel::N3))]
    #[case("minna_n2_15", Some(JapaneseLevel::N2))]
    #[case("minna_n1_1", None)]
    #[case("migii_n5_1", None)]
    #[case("minna_unknown_1", None)]
    fn test_minna_level_from_id(#[case] id: &str, #[case] expected: Option<JapaneseLevel>) {
        assert_eq!(minna_level_from_id(id), expected);
    }
}
