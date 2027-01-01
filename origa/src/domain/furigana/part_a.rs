//! Part of `furigana.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
pub(crate) fn apply_reading_spans(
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
pub(crate) fn html_escape(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            _ => result.push(c),
        }
    }
    result
}
