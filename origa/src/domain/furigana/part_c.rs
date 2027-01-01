//! Part of `furigana.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn token_to_furigana_segment(
    token: crate::domain::tokenizer::TokenInfo,
    known_kanji: &HashSet<char>,
) -> FuriganaSegment {
    let surface = token.orthographic_surface_form().to_string();
    let contains_kanji = surface.chars().any(|c| c.is_kanji());

    if contains_kanji {
        let all_kanji_known = surface
            .chars()
            .filter(|c| c.is_kanji())
            .all(|c| known_kanji.contains(&c));

        let reading = token.phonological_surface_form();
        let reading = if reading.is_empty() {
            None
        } else {
            Some(reading.to_string())
        };
        FuriganaSegment::new(surface, reading, all_kanji_known)
    } else {
        FuriganaSegment::new(surface, None, false)
    }
}
/// Precompute-path twin of [`furiganize_text`]: renders the store's
/// furigana spans for exactly this string. Returns `None` when the store
/// has no usable entry (no entry, or empty spans per the `precomputed`
/// contract) — the caller then falls back to the live path.
pub fn furiganize_text_precomputed(text: &str, known_kanji: &HashSet<char>) -> Option<String> {
    let entry = lookup_precomputed(text)?;
    if entry.furigana_spans.is_empty() {
        return None;
    }
    Some(furiganize_text_html(&spans_to_segments(
        entry.furigana_spans,
        known_kanji,
    )))
}
