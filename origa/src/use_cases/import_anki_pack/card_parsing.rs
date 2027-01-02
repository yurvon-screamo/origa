//! Turning note field strings into cards: split on the unit
//! separator, strip markup, decode the few entities Anki writes.

use serde_json::Value;

use crate::domain::OrigaError;

use super::anki_db::{extract_anki_db_bytes, open_db, query_models, query_notes};
use super::field_detection::{detect_fields, find_field_indices};
use super::{AnkiCard, AnkiFieldInfo};

const FIELD_SEP: char = '\x1f';

pub fn parse_cards(
    models: &Value,
    notes_fields: &[String],
    word_tag: &str,
    translation_tag: Option<&str>,
) -> Result<Vec<AnkiCard>, OrigaError> {
    let (word_idx, trans_idx) = find_field_indices(models, word_tag, translation_tag)?;
    let mut cards = Vec::new();
    for flds in notes_fields {
        let (word, translation) = parse_fields(flds, word_idx, trans_idx);
        if !word.is_empty() {
            cards.push(AnkiCard { word, translation });
        }
    }
    Ok(cards)
}

pub fn extract_cards(
    data: &[u8],
    word_tag: &str,
    translation_tag: Option<&str>,
) -> Result<(Vec<AnkiCard>, Vec<AnkiFieldInfo>), OrigaError> {
    let db_bytes = extract_anki_db_bytes(data)?;
    let conn = open_db(&db_bytes)?;
    let models_json = query_models(&conn)?;
    let notes_fields = query_notes(&conn)?;
    let models: Value =
        serde_json::from_str(&models_json).map_err(|e| OrigaError::AnkiInvalidFile {
            reason: format!("Failed to parse models JSON: {}", e),
        })?;
    let detected_fields = detect_fields(&models)?;
    let cards = parse_cards(&models, &notes_fields, word_tag, translation_tag)?;
    Ok((cards, detected_fields))
}

fn parse_fields(flds: &str, word_idx: usize, trans_idx: Option<usize>) -> (String, Option<String>) {
    let fields: Vec<&str> = flds.split(FIELD_SEP).collect();
    let word = clean_html(fields.get(word_idx).unwrap_or(&""));
    let translation = trans_idx.and_then(|idx| {
        let cleaned = clean_html(fields.get(idx).unwrap_or(&""));
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    });
    (word, translation)
}

fn clean_html(raw: &str) -> String {
    let mut result = String::with_capacity(raw.len());
    let mut in_tag = false;
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '<' => {
                in_tag = true;
                result.push(' ');
                i += 1;
            },
            '>' if in_tag => {
                in_tag = false;
                i += 1;
            },
            _ if in_tag => {
                i += 1;
            },
            '&' => {
                if let Some((entity, len)) = try_parse_html_entity(&chars[i..]) {
                    result.push_str(&entity);
                    i += len;
                } else {
                    result.push(chars[i]);
                    i += 1;
                }
            },
            _ => {
                result.push(chars[i]);
                i += 1;
            },
        }
    }

    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn try_parse_html_entity(chars: &[char]) -> Option<(String, usize)> {
    if chars.len() >= 6 && chars[0..6] == ['&', 'n', 'b', 's', 'p', ';'] {
        return Some((" ".to_string(), 6));
    }
    if chars.len() >= 5 && chars[0..5] == ['&', 'a', 'm', 'p', ';'] {
        return Some(("&".to_string(), 5));
    }
    if chars.len() >= 4 && chars[0..4] == ['&', 'l', 't', ';'] {
        return Some(("<".to_string(), 4));
    }
    if chars.len() >= 4 && chars[0..4] == ['&', 'g', 't', ';'] {
        return Some((">".to_string(), 4));
    }
    if chars.len() >= 6 && chars[0..6] == ['&', 'q', 'u', 'o', 't', ';'] {
        return Some(("\"".to_string(), 6));
    }
    if chars.len() >= 6 && chars[0..6] == ['&', 'a', 'p', 'o', 's', ';'] {
        return Some(("'".to_string(), 6));
    }
    if chars.len() >= 4 && chars[0] == '&' && chars[1] == '#' {
        let mut num_str = String::new();
        let mut j = 2;
        while j < chars.len() && chars[j].is_ascii_digit() {
            num_str.push(chars[j]);
            j += 1;
        }
        if j < chars.len() && chars[j] == ';' && !num_str.is_empty() {
            if let Ok(code_point) = num_str.parse::<u32>() {
                if let Some(ch) = char::from_u32(code_point) {
                    return Some((ch.to_string(), j + 1));
                }
            }
        }
    }
    None
}
