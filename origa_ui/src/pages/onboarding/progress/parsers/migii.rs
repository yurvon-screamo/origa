//! Migii level/lesson parsing: the JLPT tag in the title plus the
//! localized lesson number.

use origa::domain::JapaneseLevel;

use super::extract_number_from_text;

const LEVEL_TAGS: &[(&str, JapaneseLevel)] = &[
    ("N5", JapaneseLevel::N5),
    ("N4", JapaneseLevel::N4),
    ("N3", JapaneseLevel::N3),
    ("N2", JapaneseLevel::N2),
    ("N1", JapaneseLevel::N1),
];

pub fn parse_migii_level_lesson(title: &str) -> Option<(JapaneseLevel, usize)> {
    let level = LEVEL_TAGS
        .iter()
        .find(|(tag, _)| title.contains(tag))
        .map(|&(_, level)| level)?;

    let lesson_num = extract_number_from_text(title, "Урок ", "")
        .or_else(|| extract_number_from_text(title, "Lesson ", ""))?;

    Some((level, lesson_num))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("Migii N1 Урок 1", Some((JapaneseLevel::N1, 1)))]
    #[case("Migii N5 Lesson 10", Some((JapaneseLevel::N5, 10)))]
    #[case("Migii N4 Урок 5", Some((JapaneseLevel::N4, 5)))]
    #[case("Migii N3 Lesson 20", Some((JapaneseLevel::N3, 20)))]
    #[case("Migii N2 Урок 15", Some((JapaneseLevel::N2, 15)))]
    #[case("Migii without level", None)]
    #[case("Invalid title", None)]
    fn test_parse_migii_level_lesson(
        #[case] title: &str,
        #[case] expected: Option<(JapaneseLevel, usize)>,
    ) {
        assert_eq!(parse_migii_level_lesson(title), expected);
    }
}
