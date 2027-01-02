//! Which Anki fields are the word and the translation: detect the
//! field list a deck offers, and locate the chosen tags in a model.

use serde_json::Value;

use crate::domain::OrigaError;

use super::AnkiFieldInfo;

/// The `flds` array of every model in the models JSON, in map order.
fn model_field_lists(models: &Value) -> Vec<&Vec<Value>> {
    let Some(map) = models.as_object() else {
        return Vec::new();
    };
    map.values()
        .filter_map(|data| data["flds"].as_array())
        .collect()
}

pub(super) fn detect_fields(models: &Value) -> Result<Vec<AnkiFieldInfo>, OrigaError> {
    let mut seen = std::collections::HashSet::new();
    let mut fields = Vec::new();
    for flds in model_field_lists(models) {
        for (i, f) in flds.iter().enumerate() {
            if let Some(name) = f["name"].as_str() {
                if seen.insert(name.to_string()) {
                    fields.push(AnkiFieldInfo {
                        name: name.to_string(),
                        index: i,
                    });
                }
            }
        }
    }
    Ok(fields)
}

/// (word index, translation index) of a tag pair inside one model, if
/// the word field is present (and the translation too when asked).
fn field_indexes_in(
    flds: &[Value],
    word_tag: &str,
    translation_tag: Option<&str>,
) -> Option<(usize, Option<usize>)> {
    let mut word_idx = None;
    let mut trans_idx = None;
    for (i, f) in flds.iter().enumerate() {
        let Some(name) = f["name"].as_str() else {
            continue;
        };
        let lower = name.to_lowercase();
        if lower == word_tag.to_lowercase() {
            word_idx = Some(i);
        }
        if let Some(tag) = translation_tag
            && lower == tag.to_lowercase()
        {
            trans_idx = Some(i);
        }
    }
    match word_idx {
        Some(idx) if translation_tag.is_none() || trans_idx.is_some() => Some((idx, trans_idx)),
        _ => None,
    }
}

pub(super) fn find_field_indices(
    models: &Value,
    word_tag: &str,
    translation_tag: Option<&str>,
) -> Result<(usize, Option<usize>), OrigaError> {
    for flds in model_field_lists(models) {
        if let Some(found) = field_indexes_in(flds, word_tag, translation_tag) {
            return Ok(found);
        }
    }
    Err(OrigaError::AnkiFieldNotFound {
        field_name: word_tag.to_string(),
    })
}
