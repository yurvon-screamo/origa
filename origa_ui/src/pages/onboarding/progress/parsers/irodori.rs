//! Irodori parsing: the lesson number from the localized title or the
//! `irodori_<book>_<n>` id.

use super::{extract_number_from_text, number_after_any_prefix};

const ID_PREFIXES: &[&str] = &["irodori_nyuumon_", "irodori_shokyuu1_", "irodori_shokyuu2_"];

pub fn parse_irodori_lesson(title: &str) -> Option<usize> {
    if let Some(num) = extract_number_from_text(title, "Lesson ", "") {
        return Some(num);
    }

    if let Some(num) = extract_number_from_text(title, "Урок ", "") {
        return Some(num);
    }

    if let Some(num) = number_after_any_prefix(title, ID_PREFIXES) {
        return Some(num);
    }

    tracing::warn!(
        "Failed to parse Irodori lesson number from title: {}",
        title
    );
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("Irodori Nyuumon Lesson 1", Some(1))]
    #[case("Irodori 入門 Урок 1", Some(1))]
    #[case("Irodori Shokyuu 1 Lesson 10", Some(10))]
    #[case("Irodori 初級2 Урок 18", Some(18))]
    #[case("irodori_nyuumon_01", Some(1))]
    #[case("irodori_shokyuu1_10", Some(10))]
    #[case("irodori_shokyuu2_18", Some(18))]
    #[case("Invalid title", None)]
    fn test_parse_irodori_lesson(#[case] title: &str, #[case] expected: Option<usize>) {
        assert_eq!(parse_irodori_lesson(title), expected);
    }
}
