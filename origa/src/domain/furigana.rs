#[cfg(test)]
mod tests;

mod html_rendering;
mod preferred_readings;
mod segment_building;

pub use html_rendering::furiganize_text_html;

pub(crate) use preferred_readings::curated_entry;

pub(crate) use segment_building::spans_to_segments;

use segment_building::{annotate_single_word, token_to_furigana_segment};

use std::collections::HashSet;

use crate::dictionary::furigana_dict::{get_furigana_dict, is_furigana_dict_loaded};
use crate::domain::JapaneseText;
use crate::domain::{
    OrigaError, hiragana_to_katakana, lookup_precomputed, tokenizer::tokenize_text,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FuriganaSegment {
    text: String,
    reading: Option<String>,
    is_known: bool,
}

impl FuriganaSegment {
    pub fn new(text: String, reading: Option<String>, is_known: bool) -> Self {
        Self {
            text,
            // Owner norm 29.11 (uwuwu#1783): ruby readings are katakana on
            // every surface, whatever script the source stored. This is the
            // single entrance for readings from spans, tokens and context.
            reading: reading.map(|r| hiragana_to_katakana(&r)),
            is_known,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }

    pub fn has_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn is_known(&self) -> bool {
        self.is_known
    }
}

/// Segments for the kanji word-reading mode (uwuwu #3447, US-3): the
/// studied kanji never carries furigana — even when it is known — while
/// every other kanji follows the usual known-kanji rule. A segment that
/// bundles the target with other kanji (a dictionary entry without
/// per-kanji spans) loses its reading as a whole, target included.
pub fn furiganize_segments_kanji_reading(
    text: &str,
    known_kanji: &HashSet<char>,
    target: char,
) -> Result<Vec<FuriganaSegment>, OrigaError> {
    let mut known = known_kanji.clone();
    known.insert(target);
    // Prefer the single-word dictionary path: its per-kanji reading spans
    // keep the target in its own segment, so stripping it leaves the
    // other kanji's furigana intact. The generic path can bundle the
    // whole word into one segment; stripping that segment is the
    // documented fallback.
    let segments = match get_furigana_dict().and_then(|dict| annotate_single_word(text, dict)) {
        Some(span) => spans_to_segments(vec![span], &known),
        None => furiganize_segments(text, &known)?,
    };
    Ok(segments
        .into_iter()
        .map(|segment| {
            if segment.text().contains(target) {
                FuriganaSegment::new(segment.text().to_string(), None, true)
            } else {
                segment
            }
        })
        .collect())
}

pub fn furiganize_segments(
    text: &str,
    known_kanji: &HashSet<char>,
) -> Result<Vec<FuriganaSegment>, OrigaError> {
    // Kanji-free fast path: furigana attaches only to kanji, so texts
    // without kanji (phrase translations, Latin fragments) render as one
    // plain segment without touching any dictionary.
    if !text.contains_kanji() {
        return if text.trim().is_empty() {
            Ok(Vec::new())
        } else {
            Ok(vec![FuriganaSegment::new(text.to_string(), None, false)])
        };
    }

    // Precomputed fast path: the store is keyed by this exact render
    // string. Entries with empty spans serve token translations only —
    // see the `precomputed` module contract — and must not shadow the
    // live paths below.
    if let Some(entry) = lookup_precomputed(text)
        && !entry.furigana_spans.is_empty()
    {
        return Ok(spans_to_segments(entry.furigana_spans, known_kanji));
    }

    // Single-word fast path: card words are dictionary lemmas, so the
    // furigana dictionary answers them directly — no tokenizer needed.
    if let Some(dict) = get_furigana_dict()
        && let Some(span) = annotate_single_word(text, dict)
    {
        return Ok(spans_to_segments(vec![span], known_kanji));
    }

    if is_furigana_dict_loaded() {
        let spans = crate::domain::furigana_annotator::annotate_text(text)?;
        return Ok(spans_to_segments(spans, known_kanji));
    }

    let tokens = tokenize_text(text).map_err(|e| OrigaError::FuriganaError {
        reason: e.to_string(),
    })?;
    Ok(tokens
        .into_iter()
        .map(|token| token_to_furigana_segment(token, known_kanji))
        .collect())
}
pub fn furiganize_text(text: &str, known_kanji: &HashSet<char>) -> Result<String, OrigaError> {
    let segments = furiganize_segments(text, known_kanji)?;
    Ok(furiganize_text_html(&segments))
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
