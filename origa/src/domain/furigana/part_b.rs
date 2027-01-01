//! Part of `furigana.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
/// Single-word entry choice: the #1982 curated row wins when present,
/// then the uwuwu#2423 single-word row, then the first entry (the
/// historical behavior, kept for every not-yet-curated word — e.g.
/// 明日 stays on あした). The sentence annotator keeps using
/// `curated_entry` + hint matching only, so the single-word rows
/// never override context. Readings compare after the katakana norm.
pub(crate) fn single_word_preferred_entry<'a>(
    key: &str,
    entries: &'a [FuriganaEntry],
) -> Option<&'a FuriganaEntry> {
    curated_entry_in(PREFERRED_READINGS, key, entries)
        .or_else(|| curated_entry_in(SINGLE_WORD_PREFERRED_READINGS, key, entries))
        .or_else(|| entries.first())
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
pub fn furiganize_text_html(segments: &[FuriganaSegment]) -> String {
    segments
        .iter()
        .map(|seg| match &seg.reading {
            Some(reading) => {
                let class = if seg.is_known { "furigana-hidden furigana-ruby" } else { "furigana-ruby" };
                format!(
                    "<ruby class=\"{}\">{}<rp>(</rp><rt class=\"furigana-rt\">{}</rt><rp>)</rp></ruby>",
                    class, html_escape(&seg.text), html_escape(reading)
                )
            }
            None => html_escape(&seg.text),
        })
        .collect()
}
