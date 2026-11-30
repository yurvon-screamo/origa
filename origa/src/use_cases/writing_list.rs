//! Writing lists separated by punctuation (uwuwu#1788).
//!
//! A punctuation-separated input is a writing list only when every part is
//! an exact writing of one lemma that has a kanji writing in the same input.
//! Sentences and lists of different words keep every independent article.

use crate::domain::tokenizer::{PartOfSpeech, TokenInfo};
use crate::domain::{JapaneseChar, JapaneseText, katakana_to_hiragana, tokenize_text};

use super::writing_forms::{is_writing_list, lemma_forms};

/// Punctuation that may separate writings. Other signs stay out of scope.
const SEPARATORS: [char; 12] = [
    '、', '，', ',', '。', '．', '.', '「', '」', '『', '』', '"', '\'',
];
const MAX_PART_CHARS: usize = 12;

/// A part reduced to the reading that the form table is checked against.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WritingPart {
    pub reading: String,
    pub has_kanji: bool,
}

/// Pure contract: every part must be one exact form of the single lemma.
/// `is_verb` is part of the caller contract: `forms` came from
/// `lemma_forms(lemma, is_verb)`, the same call the writing anchors use.
pub(crate) fn is_one_writing_list(
    parts: &[WritingPart],
    lemma: &str,
    _is_verb: bool,
    forms: &[String],
) -> bool {
    if parts.len() < 2 || lemma.is_empty() || forms.is_empty() {
        return false;
    }
    if !parts.iter().any(|part| part.has_kanji) {
        return false;
    }
    parts.iter().all(|part| forms.contains(&part.reading))
}

fn split_parts(text: &str) -> Vec<&str> {
    text.split(|c: char| c.is_whitespace() || SEPARATORS.contains(&c))
        .filter(|part| !part.is_empty())
        .collect()
}

fn shape_ok(part: &str) -> bool {
    part.chars().count() <= MAX_PART_CHARS
        && part
            .chars()
            .all(|c| c.is_hiragana() || c.is_katakana() || c.is_kanji() || c == '々')
}

fn parse_kanji_part(part: &str, tokens: &[TokenInfo]) -> Option<(WritingPart, String, bool)> {
    let mut surface = String::new();
    let mut reading = String::new();
    let mut lemma = None;
    let mut is_verb = false;
    for token in tokens {
        let part_of_speech = token.part_of_speech();
        if !part_of_speech.is_vocabulary_word() && part_of_speech != &PartOfSpeech::AuxiliaryVerb {
            return None;
        }
        surface.push_str(token.orthographic_surface_form());
        reading.push_str(token.phonological_base_form());
        if part_of_speech.is_vocabulary_word() {
            if lemma.is_some() {
                return None;
            }
            lemma = Some(token.orthographic_base_form().to_string());
            is_verb = part_of_speech == &PartOfSpeech::Verb;
        }
    }
    if surface != part {
        return None;
    }
    let lemma = lemma?;
    if !lemma.contains_kanji() {
        return None;
    }
    Some((
        WritingPart {
            reading: katakana_to_hiragana(&reading),
            has_kanji: true,
        },
        lemma,
        is_verb,
    ))
}

fn parse_part(part: &str) -> Option<(WritingPart, String, bool)> {
    if part.chars().all(|c| c.is_hiragana()) {
        return Some((
            WritingPart {
                reading: part.to_string(),
                has_kanji: false,
            },
            String::new(),
            false,
        ));
    }
    if part.chars().any(|c| c.is_katakana()) {
        return None;
    }
    let tokens = tokenize_text(part).ok()?;
    if tokens.is_empty() {
        return None;
    }
    parse_kanji_part(part, &tokens)
}

/// Both accepted writing-list modes: whitespace (#1463) and punctuation (#1788).
pub(crate) fn is_writing_list_mode(text: &str) -> bool {
    is_writing_list(text) || is_punctuated_writing_list(text)
}

/// Whether the whole input is a list of writings of one word.
pub(crate) fn is_punctuated_writing_list(text: &str) -> bool {
    let parts = split_parts(text);
    if parts.len() < 2 || !parts.iter().all(|part| shape_ok(part)) {
        return false;
    }
    let mut lemma = String::new();
    let mut is_verb = false;
    let mut parsed = Vec::with_capacity(parts.len());
    for part in parts {
        let Some((writing, found_lemma, found_verb)) = parse_part(part) else {
            return false;
        };
        if !found_lemma.is_empty() {
            if lemma.is_empty() {
                lemma = found_lemma;
                is_verb = found_verb;
            } else if lemma != found_lemma {
                return false;
            }
        }
        parsed.push(writing);
    }
    if lemma.is_empty() {
        return false;
    }
    let forms = lemma_forms(&lemma, is_verb);
    is_one_writing_list(&parsed, &lemma, is_verb, &forms)
}

#[cfg(test)]
mod tests;
