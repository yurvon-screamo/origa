//! Gloss and kana primitives for the kana-duplicate classifier
//! (uwuwu#3599): verbatim port of the origa#3226 audit script helpers.

use serde_json::Value;
use std::collections::HashSet;

/// All kana by the audit script's ranges (hiragana or katakana blocks).
pub fn is_kana_only(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| {
            ('\u{3040}'..='\u{309f}').contains(&c) || ('\u{30a0}'..='\u{30ff}').contains(&c)
        })
}

/// Any CJK unified ideograph in the audit script's range.
pub fn has_kanji(s: &str) -> bool {
    s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

/// Katakana to hiragana over the audit script's range.
pub fn kata_to_hira(s: &str) -> String {
    s.chars()
        .map(|c| {
            if ('\u{30a1}'..='\u{30f6}').contains(&c) {
                char::from_u32(u32::from(c) - 0x60).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

/// ru+en gloss list of an entry: trimmed, lowercased, empties dropped.
pub fn gloss_list(entry: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for lang in ["ru", "en"] {
        let Some(list) = entry
            .get(lang)
            .and_then(Value::as_object)
            .and_then(|obj| obj.get("t"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        for gloss in list {
            let Some(gloss) = gloss.as_str() else {
                continue;
            };
            let gloss = gloss.trim().to_lowercase();
            if !gloss.is_empty() {
                out.push(gloss);
            }
        }
    }
    out
}

fn is_head_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || ('а'..='я').contains(&c)
        || ('А'..='Я').contains(&c)
        || c == 'ё'
        || c == 'Ё'
}

/// First `[0-9a-zа-яё]` token of a gloss, lowercased; the gloss itself when
/// it carries no such token (audit script behavior).
pub fn gloss_head(gloss: &str) -> String {
    let mut head = String::new();
    for c in gloss.chars() {
        if is_head_char(c) {
            head.push(c);
        } else if !head.is_empty() {
            break;
        }
    }
    if head.is_empty() {
        gloss.to_string()
    } else {
        head.to_lowercase()
    }
}

#[derive(PartialEq, Eq, Hash)]
pub(crate) enum MatchKey {
    Full(String),
    Head(String),
}

pub(crate) fn match_keys_of(entry: &Value) -> HashSet<MatchKey> {
    let mut keys = HashSet::new();
    for gloss in gloss_list(entry) {
        keys.insert(MatchKey::Head(gloss_head(&gloss)));
        keys.insert(MatchKey::Full(gloss));
    }
    keys
}

/// Indices of candidate glosses matched by a pair entry's key set.
pub(crate) fn matched_gloss_indices(
    glosses: &[String],
    pair_keys: &HashSet<MatchKey>,
) -> Vec<usize> {
    glosses
        .iter()
        .enumerate()
        .filter(|(_, gloss)| {
            pair_keys.contains(&MatchKey::Full((*gloss).clone()))
                || pair_keys.contains(&MatchKey::Head(gloss_head(gloss)))
        })
        .map(|(index, _)| index)
        .collect()
}
