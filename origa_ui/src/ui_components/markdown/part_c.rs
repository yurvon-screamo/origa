//! Part of `markdown.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Appends the text node: furigana markup when tokenization is available,
/// the raw text otherwise. Skipped subtrees (existing ruby markup) pass
/// through verbatim.
pub(crate) fn write_text_node(
    text: &str,
    in_skip: bool,
    known_kanji: &HashSet<char>,
    output: &mut String,
) {
    if in_skip {
        output.push_str(text);
        return;
    }
    // Whitespace-only nodes (e.g. the softbreak between a bold heading and
    // an inline-code badge, uwuwu#2257) pass through verbatim: the domain
    // returns an empty segment list for whitespace without kanji, which
    // used to swallow the separator between inline elements. Block-level
    // whitespace between elements is harmless — the browser collapses it.
    if text.trim().is_empty() {
        output.push_str(text);
        return;
    }
    // Precompute path first (#521): grammar markdown text nodes were keyed
    // offline; the live tokenizer path stays as the fallback for anything
    // else.
    let furigana = furiganize_text_precomputed(text, known_kanji)
        .or_else(|| furiganize_text(text, known_kanji).ok());
    match furigana {
        Some(furigana) => output.push_str(&furigana),
        None => output.push_str(text),
    }
}
