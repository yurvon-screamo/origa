//! Writing lists separated by punctuation (uwuwu#1788).
//!
//! A punctuation-separated input is a writing list only when every part is
//! an exact writing of one lemma that has a kanji writing in the same input.
//! Sentences and lists of different words keep every independent article.

use crate::domain::tokenizer::{PartOfSpeech, TokenInfo};
use crate::domain::{JapaneseChar, JapaneseText, katakana_to_hiragana, tokenize_text};

use super::writing_forms::{is_writing_list, is_writing_part, lemma_forms};

/// Punctuation that may separate writings. Other signs stay out of scope.
const SEPARATORS: [char; 12] = [
    '、', '，', ',', '。', '．', '.', '「', '」', '『', '』', '"', '\'',
];

#[derive(Debug)]
struct WritingPart {
    reading: String,
    has_kanji: bool,
}

struct ParsedPart {
    part: WritingPart,
    lemma: Option<String>,
    is_verb: bool,
}

/// Pure contract: every part must be one exact form of the single lemma.
/// `forms` comes from `lemma_forms(lemma, is_verb)` — the same call the
/// writing anchors use, with the verb flag derived by the caller.
fn is_one_writing_list(parts: &[WritingPart], lemma: &str, forms: &[String]) -> bool {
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

fn parse_kanji_part(part: &str, tokens: &[TokenInfo]) -> Option<ParsedPart> {
    let mut surface = String::new();
    let mut reading = String::new();
    let mut lemma = None;
    let mut is_verb = false;
    for token in tokens {
        let part_of_speech = token.part_of_speech();
        let joins_form_glue = part_of_speech.is_vocabulary_word()
            || part_of_speech == &PartOfSpeech::AuxiliaryVerb
            || (part_of_speech == &PartOfSpeech::Particle
                && token
                    .orthographic_surface_form()
                    .chars()
                    .all(|c| c.is_hiragana()));
        if !joins_form_glue {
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
    Some(ParsedPart {
        part: WritingPart {
            reading: katakana_to_hiragana(&reading),
            has_kanji: true,
        },
        lemma: Some(lemma),
        is_verb,
    })
}

fn parse_part(part: &str) -> Option<ParsedPart> {
    if part.chars().all(|c| c.is_hiragana()) {
        return Some(ParsedPart {
            part: WritingPart {
                reading: part.to_string(),
                has_kanji: false,
            },
            lemma: None,
            is_verb: false,
        });
    }
    // Katakana writings are out of scope: matched_run_end does not fold them.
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

pub(super) fn is_punctuated_writing_list(text: &str) -> bool {
    let parts = split_parts(text);
    if parts.len() < 2 || !parts.iter().all(|part| is_writing_part(part)) {
        return false;
    }
    let mut lemma = None;
    let mut is_verb = false;
    let mut parsed = Vec::with_capacity(parts.len());
    for part in parts {
        let Some(piece) = parse_part(part) else {
            return false;
        };
        if let Some(found_lemma) = piece.lemma {
            if lemma.is_none() {
                lemma = Some(found_lemma);
                is_verb = piece.is_verb;
            } else if lemma.as_deref() != Some(found_lemma.as_str()) {
                return false;
            }
        }
        parsed.push(piece.part);
    }
    let Some(lemma) = lemma else {
        return false;
    };
    let forms = lemma_forms(&lemma, is_verb);
    is_one_writing_list(&parsed, &lemma, &forms)
}

#[cfg(test)]
mod tests;
