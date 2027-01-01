//! Part of `parsers.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub fn parse_irodori_lesson(title: &str) -> Option<usize> {
    if let Some(num) = extract_number_from_text(title, "Lesson ", "") {
        return Some(num);
    }

    if let Some(num) = extract_number_from_text(title, "Урок ", "") {
        return Some(num);
    }

    let prefixes = ["irodori_nyuumon_", "irodori_shokyuu1_", "irodori_shokyuu2_"];
    for prefix in prefixes {
        if let Some(start_idx) = title.find(prefix) {
            let start = start_idx + prefix.len();
            let rest = &title[start..];
            let end = rest.find('_').unwrap_or(rest.len());
            let num_str = &rest[..end];
            if let Ok(num) = num_str.parse::<usize>() {
                return Some(num);
            }
        }
    }

    tracing::warn!(
        "Failed to parse Irodori lesson number from title: {}",
        title
    );
    None
}
