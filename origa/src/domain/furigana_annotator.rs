use crate::dictionary::furigana_dict::{
    FuriganaEntry, FuriganaStore, ReadingSpan, get_furigana_dict,
};
use crate::domain::OrigaError;
use crate::domain::furigana::preferred_entry;
use crate::domain::tokenizer::{TokenInfo, tokenize_text};
use serde::{Deserialize, Serialize};

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct AnnotatedSpan {
    pub text: String,
    pub reading: Option<String>,
    pub reading_spans: Vec<ReadingSpan>,
}

enum InternalToken {
    Single {
        surface: String,
        lookup_text: String,
        reading_hint: Option<String>,
    },
    Merged {
        text: String,
    },
}

pub fn annotate_text(text: &str) -> Result<Vec<AnnotatedSpan>, OrigaError> {
    let dict = get_furigana_dict().ok_or(OrigaError::FuriganaError {
        reason: "Furigana dictionary not loaded".to_string(),
    })?;

    let tokens = tokenize_text(text)?;
    if tokens.is_empty() {
        return Ok(vec![]);
    }

    let internal_tokens = build_internal_tokens(&tokens, dict);

    Ok(internal_tokens
        .into_iter()
        .map(|token| resolve_annotation(token, dict))
        .collect())
}

fn build_internal_tokens(tokens: &[TokenInfo], dict: &FuriganaStore) -> Vec<InternalToken> {
    if tokens.is_empty() {
        return vec![];
    }

    let mut result = Vec::new();
    let mut buffer_start: usize = 0;
    let mut buffer_end: usize = 1;
    let mut possibilities = dict.lookup_prefixed(tokens[0].orthographic_surface_form());

    while buffer_start < tokens.len() {
        let next_exists = buffer_end < tokens.len();

        let current_substring = concat_surfaces(&tokens[buffer_start..buffer_end]);
        let possibilities_remain = possibilities
            .iter()
            .any(|p| p.text.starts_with(current_substring.as_str()));

        if next_exists && possibilities_remain {
            buffer_end += 1;
            continue;
        }

        let longest_end = find_longest_match(tokens, buffer_start, buffer_end, &possibilities);

        if longest_end <= buffer_start + 1 {
            let token = &tokens[buffer_start];
            let hint_raw = token.phonological_surface_form();
            let reading_hint = if hint_raw.is_empty() {
                None
            } else {
                Some(hint_raw.to_string())
            };
            result.push(InternalToken::Single {
                surface: token.orthographic_surface_form().to_string(),
                lookup_text: token.orthographic_base_form().to_string(),
                reading_hint,
            });
            buffer_start += 1;
        } else {
            let text = concat_surfaces(&tokens[buffer_start..longest_end]);
            result.push(InternalToken::Merged { text });
            buffer_start = longest_end;
        }

        buffer_end = buffer_start + 1;
        if let Some(t) = tokens.get(buffer_start) {
            possibilities = dict.lookup_prefixed(t.orthographic_surface_form());
        }
    }

    result
}

fn find_longest_match(
    tokens: &[TokenInfo],
    buffer_start: usize,
    buffer_end: usize,
    possibilities: &[FuriganaEntry],
) -> usize {
    let mut longest_end = buffer_end;
    while longest_end > buffer_start {
        let substring = concat_surfaces(&tokens[buffer_start..longest_end]);
        if possibilities.iter().any(|p| p.text == substring) {
            break;
        }
        longest_end -= 1;
    }
    longest_end
}

fn concat_surfaces(tokens: &[TokenInfo]) -> String {
    tokens
        .iter()
        .map(|t| t.orthographic_surface_form())
        .collect()
}

fn resolve_annotation(token: InternalToken, dict: &FuriganaStore) -> AnnotatedSpan {
    match token {
        InternalToken::Single {
            surface,
            lookup_text,
            reading_hint,
        } => {
            let entries = dict.lookup_word(&lookup_text);

            if let Some(best) = preferred_entry(&lookup_text, &entries) {
                AnnotatedSpan {
                    text: surface,
                    reading: Some(best.reading.clone()),
                    reading_spans: best
                        .reading_spans
                        .iter()
                        .map(|s| ReadingSpan {
                            start_index: s.start_index,
                            end_index: s.end_index,
                            text: s.text.clone(),
                        })
                        .collect(),
                }
            } else {
                AnnotatedSpan {
                    text: surface,
                    reading: reading_hint,
                    reading_spans: vec![],
                }
            }
        },
        InternalToken::Merged { text } => {
            let entries = dict.lookup_word(&text);
            if let Some(best) = preferred_entry(&text, &entries) {
                AnnotatedSpan {
                    text,
                    reading: Some(best.reading.clone()),
                    reading_spans: best
                        .reading_spans
                        .iter()
                        .map(|s| ReadingSpan {
                            start_index: s.start_index,
                            end_index: s.end_index,
                            text: s.text.clone(),
                        })
                        .collect(),
                }
            } else {
                AnnotatedSpan {
                    text,
                    reading: None,
                    reading_spans: vec![],
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Embedded furigana dictionary (corpus-free); the tokenizer fixture
    /// is loaded by the `real_dictionaries_or_skip!` guard at test sites.
    fn setup_furigana_dict() {
        let content = "\
食べる|たべる|0:た
食べ物|たべもの|0:たべ;2:もの
大人|おとな|0-1:おとな
大人|だいじん|0-1:だいじん
指|ゆび|0:ゆび
";
        let _ = crate::dictionary::furigana_dict::init_furigana_dict(content);
    }

    #[test]
    fn annotate_text_returns_empty_for_empty_input() {
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let result = annotate_text("").unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn annotate_text_produces_spans_for_known_word() {
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let result = annotate_text("食べ物").unwrap();
        assert!(!result.is_empty());

        let food = result.iter().find(|s| s.text.contains('食'));
        assert!(food.is_some());
        let span = food.unwrap();
        assert!(span.reading.is_some());
        assert!(!span.reading_spans.is_empty());
    }

    #[test]
    fn annotate_text_fallback_when_no_dict_entry() {
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let result = annotate_text("食べます").unwrap();
        assert!(!result.is_empty());

        let tabe = result.iter().find(|s| s.text == "食べ");
        assert!(tabe.is_some());
        assert!(tabe.unwrap().reading.is_some());
    }

    // 明日 has multiple readings: あした (most common), あす (literary),
    // みょうにち (formal). JmdictFurigana.txt lists them in frequency order.
    // The annotator must pick the FIRST entry (most common = あした), not
    // reorder based on Lindera's phonological_surface_form which can return
    // the literary reading あす.
    fn teki_dict() -> FuriganaStore {
        // Corpus order: かたき first, てき second (uwuwu#1982).
        let content = "\
敵|かたき|0:かたき
敵|てき|0:てき
";
        FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(content).unwrap(),
        )
    }

    /// uwuwu#1982: in a sentence without context pairs the Single path must
    /// resolve 敵 to its curated reading てき, not the first entry かたき.
    #[test]
    fn teki_single_token_uses_teki_despite_first_entry() {
        let dict = teki_dict();
        let token = InternalToken::Single {
            surface: "敵".to_string(),
            lookup_text: "敵".to_string(),
            reading_hint: Some("テキ".to_string()),
        };

        let span = resolve_annotation(token, &dict);

        assert_eq!(span.reading.as_deref(), Some("てき"));
    }

    /// uwuwu#1982 key pin: the curated table is indexed by the `lookup_word`
    /// key (`lookup_text`), not the token surface — a surface that differs
    /// from the lemma must still resolve through the lemma's entry.
    #[test]
    fn teki_single_token_key_is_lookup_text_not_surface() {
        let dict = teki_dict();
        let token = InternalToken::Single {
            surface: "敵に".to_string(),
            lookup_text: "敵".to_string(),
            reading_hint: Some("テキ".to_string()),
        };

        let span = resolve_annotation(token, &dict);

        assert_eq!(span.text, "敵に");
        assert_eq!(span.reading.as_deref(), Some("てき"));
    }

    /// uwuwu#1982: the Merged branch applies the same curated choice.
    #[test]
    fn teki_merged_token_uses_teki() {
        let dict = teki_dict();

        let span = resolve_annotation(
            InternalToken::Merged {
                text: "敵".to_string(),
            },
            &dict,
        );

        assert_eq!(span.reading.as_deref(), Some("てき"));
    }

    #[test]
    fn annotate_text_picks_most_frequent_reading_for_multi_reading_word() {
        // Build a local dictionary to avoid depending on test execution
        // order — the global OnceLock may already be populated by other
        // test modules with inline data that doesn't include 明日.
        let content = "\
明日|あした|0-1:あした
明日|あす|0-1:あす
";
        let dict = FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(content).unwrap(),
        );

        // Resolve the annotation for the 明日 token as a Single-type
        // InternalToken — this is the path that previously called
        // sort_by_reading_hint and could pick the wrong reading.
        let token = InternalToken::Single {
            surface: "明日".to_string(),
            lookup_text: "明日".to_string(),
            reading_hint: Some("アス".to_string()),
        };
        let span = resolve_annotation(token, &dict);

        let reading = span.reading.as_ref().expect("明日 should have a reading");
        // The reading_hint was アス (literary) — the annotator must NOT
        // use it and must pick the first dictionary entry instead.
        // The annotator keeps the source reading; segment construction
        // normalizes it to katakana for consumers (uwuwu#1783).
        assert_eq!(
            reading, "あした",
            "明日 should use the most frequent reading あした, got {}",
            reading
        );
    }
}
