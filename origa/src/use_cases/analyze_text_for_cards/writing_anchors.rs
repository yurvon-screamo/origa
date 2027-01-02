//! Writing anchors of a writing-list input: the canonical spelling
//! the user typed, and which token runs are only its kana variants.
//! Only a writing list collapses to one representative (uwuwu#1463).

use crate::domain::tokenizer::TokenInfo;
use crate::domain::{JapaneseChar, JapaneseText, PartOfSpeech};

use super::super::writing_forms::{hiragana_reading, lemma_forms, verb_forms};

/// Канони́ческое написание, которое пользователь явно напечатал во вводе.
/// Только для списка написаний одного слова; статьи словаря не меняются.
pub(super) struct WritingAnchor {
    pub(super) lemma: String,
    /// Точные написания, которые считаются вариантами этой леммы.
    pub(super) forms: Vec<String>,
}

pub(super) fn writing_anchors(tokens: &[TokenInfo], text: &str) -> Vec<WritingAnchor> {
    tokens
        .iter()
        .filter(|token| token.part_of_speech().is_vocabulary_word())
        .filter_map(|token| {
            let lemma = token.orthographic_base_form();
            if !lemma.contains_kanji() || !text.contains(lemma) {
                return None;
            }
            // Чтения леммы, не спряжённой поверхности: у 書いた чтение
            // поверхности かい, а у леммы 書く — かく (C2, NFT-3).
            // Многочтенийные леммы (入る: いる и はいる) дают все формы.
            let is_verb = token.part_of_speech() == &PartOfSpeech::Verb;
            let mut forms = lemma_forms(lemma, is_verb);
            if forms.is_empty() {
                forms = if is_verb {
                    verb_forms(&hiragana_reading(token))
                } else {
                    vec![hiragana_reading(token)]
                };
            }
            Some(WritingAnchor {
                lemma: lemma.to_string(),
                forms,
            })
        })
        .collect()
}

/// Индексы токенов, чьи склейки хираганских поверхностей точно равны одной из
/// форм опоры (お + もう → おもう, う + たった → うたった). Префиксы и сокуон
/// совпадением не считаются — самостоятельные слова не пропадают.
fn matched_run_end(tokens: &[TokenInfo], start: usize, forms: &[String]) -> Option<usize> {
    let mut spelled = String::new();
    for (offset, token) in tokens.iter().enumerate().skip(start) {
        let surface = token.orthographic_surface_form();
        if !surface.chars().all(|c| c.is_hiragana()) {
            return None;
        }
        spelled.push_str(surface);
        if forms.contains(&spelled) {
            return Some(offset);
        }
        if !forms.iter().any(|form| form.starts_with(&spelled)) {
            return None;
        }
    }
    None
}

pub(super) fn variant_indices(tokens: &[TokenInfo], anchors: &[WritingAnchor]) -> Vec<usize> {
    let mut covered = std::collections::HashSet::new();
    for anchor in anchors {
        for start in 0..tokens.len() {
            if let Some(end) = matched_run_end(tokens, start, &anchor.forms) {
                covered.extend(start..=end);
            }
        }
    }
    let mut indices: Vec<usize> = covered.into_iter().collect();
    indices.sort_unstable();
    indices
}

/// Вариант ли это написания опоры — только точное совпадение склейки с одной
/// из её форм. Части слова, совпадающие по префиксу, не отбрасываются.
pub(super) fn is_variant_of_anchor(
    base: &str,
    anchors: &[WritingAnchor],
    index: usize,
    variants: &[usize],
) -> bool {
    variants.binary_search(&index).is_ok() && anchors.iter().any(|anchor| anchor.lemma != base)
}
