//! Part of `analyze_text_for_cards.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Числительная поверхность: кандзи-числа, 〇 и арабские цифры. Судачи
/// помечает числительные внутри сочетаний как Noun (一本 → 一/Noun +
/// 本/Suffix), поэтому одного POS `Numeral` недостаточно.
pub(crate) fn is_numeral_surface(surface: &str) -> bool {
    const NUMERALS: &str = "一二三四五六七八九十百千万億〇0123456789";
    let mut chars = surface.chars();
    match chars.next() {
        Some(first) if NUMERALS.contains(first) => chars.all(|c| NUMERALS.contains(c)),
        _ => false,
    }
}
pub(crate) fn writing_anchors(tokens: &[TokenInfo], text: &str) -> Vec<WritingAnchor> {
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
pub(crate) fn matched_run_end(
    tokens: &[TokenInfo],
    start: usize,
    forms: &[String],
) -> Option<usize> {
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
