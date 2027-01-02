//! Duolingo module/unit parsing: the localized title formats and the
//! `module_N_unit_M` id format, tried in order.

use super::extract_number_from_text;

/// (module start marker, module end marker, unit start marker) per format.
const RU_FORMATS: &[(&str, &str, &str)] = &[
    ("Модуль ", " Раздел", "Раздел "),
    ("Модуль ", " Юнит", "Юнит "),
    ("module_", "_unit", "unit_"),
];
const EN_FORMATS: &[(&str, &str, &str)] = &[
    ("Section ", " Unit", "Unit "),
    ("Module ", " Unit", "Unit "),
    ("module_", "_unit", "unit_"),
];

pub fn parse_duolingo_module_unit(title: &str, is_ru: bool) -> Option<(usize, usize)> {
    let formats = if is_ru { RU_FORMATS } else { EN_FORMATS };
    for &(module_start, module_end, unit_start) in formats {
        let Some(module_num) = extract_number_from_text(title, module_start, module_end) else {
            continue;
        };
        if let Some(unit_num) = extract_number_from_text(title, unit_start, "") {
            return Some((module_num, unit_num));
        }
    }

    tracing::warn!("Failed to parse Duolingo module/unit from title: {}", title);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("Duolingo 「RU」 - Модуль 5 Раздел 1", true, Some((5, 1)))]
    #[case("Duolingo 「RU」 - Модуль 6 Раздел 48", true, Some((6, 48)))]
    #[case("Duolingo 「RU」 - Модуль 1 Раздел 1", true, Some((1, 1)))]
    #[case("Duolingo 「RU」 - Модуль 2 Юнит 9", true, Some((2, 9)))]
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
    #[case("Duolingo - Module 3 Unit 7", false, Some((3, 7)))]
    #[case("duolingo_ru_module_1_unit_2", true, Some((1, 2)))]
    #[case("Invalid title", false, None)]
    #[case("Duolingo - без unit", false, None)]
    fn test_parse_duolingo_module_unit_en(
        #[case] title: &str,
        #[case] is_ru: bool,
        #[case] expected: Option<(usize, usize)>,
    ) {
        assert_eq!(parse_duolingo_module_unit(title, is_ru), expected);
    }
}
