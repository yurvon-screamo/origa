use origa::domain::JapaneseLevel;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


pub fn extract_number_from_text(
    text: &str,
    pattern_start: &str,
    pattern_end: &str,
) -> Option<usize> {
    let start_idx = text.find(pattern_start)?;
    let after_start = &text[start_idx + pattern_start.len()..];
    let number_str = if pattern_end.is_empty() {
        after_start.trim()
    } else {
        let end_idx = after_start.find(pattern_end)?;
        after_start[..end_idx].trim()
    };
    number_str.parse::<usize>().ok()
}


#[cfg(test)]
mod parser_tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("Duolingo 「RU」 - Модуль 5 Раздел 1", true, Some((5, 1)))]
    #[case("Duolingo 「RU」 - Модуль 6 Раздел 48", true, Some((6, 48)))]
    #[case("Duolingo 「RU」 - Модуль 1 Раздел 1", true, Some((1, 1)))]
    #[case("Invalid title", true, None)]
    #[case("Duolingo - без модуля", true, None)]
    fn test_parse_duolingo_module_unit_ru(
        #[case] title: &str,
        #[case] is_ru: bool,
        #[case] expected: Option<(usize, usize)>,
    ) {
        assert_eq!(parse_duolingo_module_unit(title, is_ru), expected);
    }

    #[rstest]
    #[case("Duolingo 「EN」 - Section 5 Unit 1", false, Some((5, 1)))]
    #[case("Duolingo 「EN」 - Section 10 Unit 25", false, Some((10, 25)))]
    #[case("Duolingo - Section 1 Unit 1", false, Some((1, 1)))]
    #[case("Invalid title", false, None)]
    #[case("Duolingo - без unit", false, None)]
    fn test_parse_duolingo_module_unit_en(
        #[case] title: &str,
        #[case] is_ru: bool,
        #[case] expected: Option<(usize, usize)>,
    ) {
        assert_eq!(parse_duolingo_module_unit(title, is_ru), expected);
    }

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
