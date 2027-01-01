//! Part of `parsers.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
    let re_patterns = ["minna_n5_", "minna_n4_", "minna_n3_", "minna_n2_"];
    for pattern in re_patterns {
        if title.contains(pattern) {
            if let Some(start_idx) = title.find(pattern) {
                let start = start_idx + pattern.len();
                let rest = &title[start..];
                let end = rest.find('_').unwrap_or(rest.len());
                let num_str = &rest[..end];
                if let Ok(num) = num_str.parse::<usize>() {
                    return Some(num);
                }
            }
        }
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
