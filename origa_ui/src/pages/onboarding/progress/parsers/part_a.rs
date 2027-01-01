//! Part of `parsers.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub fn parse_duolingo_module_unit(title: &str, is_ru: bool) -> Option<(usize, usize)> {
    // Try Russian format first if is_ru
    if is_ru {
        // Try "Модуль X Раздел Y" format
        if let Some(module_num) = extract_number_from_text(title, "Модуль ", " Раздел")
        {
            if let Some(unit_num) = extract_number_from_text(title, "Раздел ", "") {
                return Some((module_num, unit_num));
            }
        }

        // Try "Модуль X Юнит Y" format (alternative Russian)
        if let Some(module_num) = extract_number_from_text(title, "Модуль ", " Юнит") {
            if let Some(unit_num) = extract_number_from_text(title, "Юнит ", "") {
                return Some((module_num, unit_num));
            }
        }

        // Try extracting from ID if title parsing fails
        // e.g., "duolingo_ru_module_1_unit_2"
        if let Some(module_num) = extract_number_from_text(title, "module_", "_unit") {
            if let Some(unit_num) = extract_number_from_text(title, "unit_", "") {
                return Some((module_num, unit_num));
            }
        }
    } else {
        // Try English format "Section X Unit Y"
        if let Some(module_num) = extract_number_from_text(title, "Section ", " Unit") {
            if let Some(unit_num) = extract_number_from_text(title, "Unit ", "") {
                return Some((module_num, unit_num));
            }
        }

        // Try "Module X Unit Y" format (alternative English)
        if let Some(module_num) = extract_number_from_text(title, "Module ", " Unit") {
            if let Some(unit_num) = extract_number_from_text(title, "Unit ", "") {
                return Some((module_num, unit_num));
            }
        }

        // Try extracting from ID if title parsing fails
        if let Some(module_num) = extract_number_from_text(title, "module_", "_unit") {
            if let Some(unit_num) = extract_number_from_text(title, "unit_", "") {
                return Some((module_num, unit_num));
            }
        }
    }

    // Log warning if parsing fails
    tracing::warn!("Failed to parse Duolingo module/unit from title: {}", title);
    None
}
pub fn parse_migii_level_lesson(title: &str) -> Option<(JapaneseLevel, usize)> {
    let level = if title.contains("N5") {
        JapaneseLevel::N5
    } else if title.contains("N4") {
        JapaneseLevel::N4
    } else if title.contains("N3") {
        JapaneseLevel::N3
    } else if title.contains("N2") {
        JapaneseLevel::N2
    } else if title.contains("N1") {
        JapaneseLevel::N1
    } else {
        return None;
    };

    let lesson_num = extract_number_from_text(title, "Урок ", "")
        .or_else(|| extract_number_from_text(title, "Lesson ", ""))?;

    Some((level, lesson_num))
}
