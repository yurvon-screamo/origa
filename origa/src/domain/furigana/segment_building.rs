//! Segment building: annotated spans and tokens become
//! `FuriganaSegment`s, applying per-span readings against the known
//! kanji set.

use std::collections::HashSet;

use crate::dictionary::furigana_dict::{FuriganaStore, ReadingSpan};
use crate::domain::furigana_annotator::AnnotatedSpan;
use crate::domain::japanese::JapaneseChar;

use super::FuriganaSegment;
use super::preferred_readings::single_word_preferred_entry;

/// Resolves the furigana of a whole string treated as one dictionary
/// word. Mirrors the `Single` branch of the annotator's
/// `resolve_annotation` (katakana-normalized reading, span layout), but
/// skips tokenization: the caller guarantees the text is already a lemma.
pub(super) fn annotate_single_word(text: &str, dict: &FuriganaStore) -> Option<AnnotatedSpan> {
    let entries = dict.lookup_word(text);
    let best = single_word_preferred_entry(text, &entries)?;
    Some(AnnotatedSpan {
        text: text.to_string(),
        reading: Some(best.reading.clone()),
        reading_spans: best
            .reading_spans
            .iter()
            .map(|span| ReadingSpan {
                start_index: span.start_index,
                end_index: span.end_index,
                text: span.text.clone(),
            })
            .collect(),
    })
}

pub(super) fn token_to_furigana_segment(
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

pub(crate) fn spans_to_segments(
    spans: Vec<AnnotatedSpan>,
    known_kanji: &HashSet<char>,
) -> Vec<FuriganaSegment> {
    spans
        .into_iter()
        .flat_map(|span| {
            let has_kanji = span.text.chars().any(|c| c.is_kanji());
            if span.reading_spans.is_empty() || !has_kanji {
                let reading = if has_kanji { span.reading } else { None };
                let is_known = reading.is_some()
                    && span
                        .text
                        .chars()
                        .filter(|c| c.is_kanji())
                        .all(|c| known_kanji.contains(&c));
                vec![FuriganaSegment::new(span.text, reading, is_known)]
            } else {
                apply_reading_spans(&span.text, &span.reading_spans, known_kanji)
            }
        })
        .collect()
}

pub(super) fn apply_reading_spans(
    text: &str,
    spans: &[ReadingSpan],
    known_kanji: &HashSet<char>,
) -> Vec<FuriganaSegment> {
    let chars: Vec<char> = text.chars().collect();

    // Reading spans come from the JmdictFurigana entry matched by lemma, but
    // they are laid over the token surface. With SudachiDict the surface can
    // be shorter than the dictionary word (and indices are char-based there),
    // so an out-of-range span used to panic mid-poll and kill the wasm
    // executor. Any span that does not fit the surface exactly is dropped,
    // and the segment carries no reading at all (uwuwu#2259): attaching the
    // first partial span text to the whole segment taught readings like
    // フレア over 触, which is worse than no ruby.
    let spans_fit = !spans.is_empty()
        && spans
            .iter()
            .all(|s| s.end_index < chars.len() && s.start_index <= s.end_index);
    if !spans_fit {
        return vec![FuriganaSegment::new(text.to_string(), None, false)];
    }

    let mut segments = Vec::new();
    let mut last_end: usize = 0;

    for span in spans {
        let start = span.start_index;
        let end = span.end_index;

        if start > last_end {
            let gap: String = chars[last_end..start].iter().collect();
            if !gap.is_empty() {
                segments.push(FuriganaSegment::new(gap, None, false));
            }
        }

        let base_text: String = chars[start..=end].iter().collect();
        let is_known = base_text
            .chars()
            .filter(|c| c.is_kanji())
            .all(|c| known_kanji.contains(&c));
        segments.push(FuriganaSegment::new(
            base_text,
            Some(span.text.clone()),
            is_known,
        ));

        last_end = end + 1;
    }

    if last_end < chars.len() {
        let tail: String = chars[last_end..].iter().collect();
        if !tail.is_empty() {
            segments.push(FuriganaSegment::new(tail, None, false));
        }
    }

    segments
}
