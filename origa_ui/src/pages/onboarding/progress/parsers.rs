//! Textbook title parsers for the onboarding progress import: one
//! module per book family (duolingo, migii, minna, irodori) over the
//! shared number-extraction helpers below.

mod duolingo;
mod irodori;
mod migii;
mod minna;

pub use duolingo::parse_duolingo_module_unit;
pub use irodori::parse_irodori_lesson;
pub use migii::parse_migii_level_lesson;
pub use minna::{minna_level_from_id, parse_minna_lesson};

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

/// The number right after the first matching id prefix (`minna_n5_12`,
/// `irodori_nyuumon_01`): the run up to the next `_` must parse.
pub(super) fn number_after_any_prefix(title: &str, prefixes: &[&str]) -> Option<usize> {
    for prefix in prefixes {
        let Some(start_idx) = title.find(prefix) else {
            continue;
        };
        let rest = &title[start_idx + prefix.len()..];
        let end = rest.find('_').unwrap_or(rest.len());
        if let Ok(num) = rest[..end].parse::<usize>() {
            return Some(num);
        }
    }
    None
}
