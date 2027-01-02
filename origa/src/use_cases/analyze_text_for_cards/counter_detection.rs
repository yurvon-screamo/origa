//! Counter-suffix detection in analyzed text (issue #415): pairs of
//! adjacent numeral -> suffix tokens against the counters registry,
//! and whether the user already knows a suffix as a counter card.

use crate::domain::{PartOfSpeech, User};

/// Числительная поверхность: кандзи-числа, 〇 и арабские цифры. Судачи
/// помечает числительные внутри сочетаний как Noun (一本 → 一/Noun +
/// 本/Suffix), поэтому одного POS `Numeral` недостаточно.
fn is_numeral_surface(surface: &str) -> bool {
    const NUMERALS: &str = "一二三四五六七八九十百千万億〇0123456789";
    let mut chars = surface.chars();
    match chars.next() {
        Some(first) if NUMERALS.contains(first) => chars.all(|c| NUMERALS.contains(c)),
        _ => false,
    }
}

fn is_numeral_token(token: &crate::domain::tokenizer::TokenInfo) -> bool {
    token.part_of_speech() == &PartOfSpeech::Numeral
        || (token.part_of_speech() == &PartOfSpeech::Noun
            && is_numeral_surface(token.orthographic_surface_form()))
}

/// Пары соседних токенов «числительное → счётный суффикс»: (суффикс,
/// чтение). Только суффиксы из загруженного реестра счётчиков.
pub(super) fn detected_counter_suffixes(
    tokens: &[crate::domain::tokenizer::TokenInfo],
) -> Vec<(String, String)> {
    if !crate::dictionary::counters::is_counters_loaded() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut prev_numeral = false;
    for token in tokens {
        let is_pair = prev_numeral
            && token.part_of_speech() == &PartOfSpeech::Suffix
            && crate::dictionary::counters::get_counter(token.orthographic_surface_form())
                .is_some();
        if is_pair {
            result.push((
                token.orthographic_surface_form().to_string(),
                token.phonological_surface_form().to_string(),
            ));
        }
        prev_numeral = is_numeral_token(token);
    }
    result
}

pub(super) fn user_knows_counter(user: &User, suffix: &str) -> bool {
    user.knowledge_set()
        .study_cards()
        .values()
        .any(|sc| matches!(sc.card(), crate::domain::Card::Counter(c) if c.suffix() == suffix))
}
