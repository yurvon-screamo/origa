//! Part of `import_anki_pack.rs`, extracted without behavior change (uwuwu#3493).

use super::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports)]
mod part_b;


pub(crate) fn find_field_indices(
    models: &Value,
    word_tag: &str,
    translation_tag: Option<&str>,
) -> Result<(usize, Option<usize>), OrigaError> {
    if let Some(map) = models.as_object() {
        for (_id, data) in map {
            if let Some(flds) = data["flds"].as_array() {
                let mut word_idx = None;
                let mut trans_idx = None;

                for (i, f) in flds.iter().enumerate() {
                    if let Some(name) = f["name"].as_str() {
                        let lower = name.to_lowercase();
                        if lower == word_tag.to_lowercase() {
                            word_idx = Some(i);
                        }
                        if let Some(tag) = translation_tag {
                            if lower == tag.to_lowercase() {
                                trans_idx = Some(i);
                            }
                        }
                    }
                }

                if let Some(idx) = word_idx
                    && (translation_tag.is_none() || trans_idx.is_some())
                {
                    return Ok((idx, trans_idx));
                }
            }
        }
    }
    Err(OrigaError::AnkiFieldNotFound {
        field_name: word_tag.to_string(),
    })
}
pub(crate) fn clean_html(raw: &str) -> String {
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

