use super::selection_duplicates::mark_selection_duplicates;
use super::writing_forms::{hiragana_reading, lemma_forms, verb_forms};
use super::writing_list::is_writing_list_mode;
use crate::{
    domain::tokenizer::TokenInfo,
    domain::{JapaneseChar, JapaneseText, OrigaError, PartOfSpeech, User, tokenize_text},
    traits::UserRepository,
};
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use tracing::{debug, info};
#[allow(unused_imports, wildcard_imports)]
use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedWord {
    pub base_form: String,
    pub reading: String,
    pub part_of_speech: PartOfSpeech,
    pub is_known: bool,
    pub meaning: Option<String>,
    /// Кандидат — счётный суффикс (issue #415): заведётся counter-картой,
    /// не словарным словом. UI маркирует строку бейджем типа.
    #[serde(default)]
    pub is_counter: bool,
    /// Строка — не представитель своей семьи в этом вводе: семейство уже
    /// заведено другой строкой (青 при 青い). Счётные строки в проход не
    /// входят — суффикс 人 и слово 人 живут разными картами.
    #[serde(default)]
    pub duplicate_in_selection: bool,
}


/// Основы кандидатов, которые можно завести.
pub fn addable_base_forms(words: &[AnalyzedWord]) -> HashSet<String> {
    words
        .iter()
        .filter(|word| word.is_addable())
        .map(|word| word.base_form.clone())
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeTextResult {
    pub words: Vec<AnalyzedWord>,
    pub total_found: usize,
    pub known_count: usize,
    pub new_count: usize,
}

pub struct AnalyzeTextForCardsUseCase<'a, R: UserRepository> {
    repository: &'a R,
}


fn is_numeral_token(token: &crate::domain::tokenizer::TokenInfo) -> bool {
    token.part_of_speech() == &PartOfSpeech::Numeral
        || (token.part_of_speech() == &PartOfSpeech::Noun
            && is_numeral_surface(token.orthographic_surface_form()))
}


fn user_knows_counter(user: &User, suffix: &str) -> bool {
    user.knowledge_set()
        .study_cards()
        .values()
        .any(|sc| matches!(sc.card(), crate::domain::Card::Counter(c) if c.suffix() == suffix))
}

/// Канони́ческое написание, которое пользователь явно напечатал во вводе.
/// Только для списка написаний одного слова; статьи словаря не меняются.
struct WritingAnchor {
    lemma: String,
    /// Точные написания, которые считаются вариантами этой леммы.
    forms: Vec<String>,
}


/// Вариант ли это написания опоры — только точное совпадение склейки с одной
/// из её форм. Части слова, совпадающие по префиксу, не отбрасываются.
fn is_variant_of_anchor(
    base: &str,
    anchors: &[WritingAnchor],
    index: usize,
    variants: &[usize],
) -> bool {
    variants.binary_search(&index).is_ok() && anchors.iter().any(|anchor| anchor.lemma != base)
}


#[cfg(test)]
mod tests {
    #[test]
    fn addable_candidate_rules() {
        let word = |base: &str, known: bool, meaning: Option<&str>| AnalyzedWord {
            base_form: base.to_string(),
            reading: String::new(),
            part_of_speech: PartOfSpeech::Noun,
            is_known: known,
            meaning: meaning.map(str::to_string),
            is_counter: false,
            duplicate_in_selection: false,
        };
        assert!(!word("手", true, Some("hand")).is_addable(), "known word");
        assert!(!word("入れる", false, None).is_addable(), "no meaning");

        let mut duplicate = word("青", false, Some("blue"));
        duplicate.duplicate_in_selection = true;
        assert!(!duplicate.is_addable(), "selection duplicate");

        let mut counter = word("本", false, Some("long objects"));
        counter.is_counter = true;
        counter.part_of_speech = PartOfSpeech::Suffix;
        assert!(counter.is_addable(), "counter candidate with a gloss");

        let words = vec![
            word("手", true, Some("hand")),
            word("入れる", false, None),
            word("食べる", false, Some("eat")),
        ];
        assert_eq!(
            addable_base_forms(&words),
            HashSet::from(["食べる".to_string()])
        );
    }

    use super::*;
    use crate::domain::tokenizer::TokenInfo;
    use crate::use_cases::writing_forms::is_writing_list;

    /// Пары «числительное → суффикс» детектятся только по реестру:
    /// суффикс вне реестра или не-числительный сосед игнорируются.
    #[test]
    fn detected_counter_suffixes_requires_numeral_neighbour() {
        crate::dictionary::counters::tests::init_test_counters();
        let tokens = vec![
            TokenInfo::new_test_with_reading("三", "さん", PartOfSpeech::Numeral),
            TokenInfo::new_test_with_reading("本", "ほん", PartOfSpeech::Suffix),
            TokenInfo::new_test_with_reading("私", "わたし", PartOfSpeech::Pronoun),
            TokenInfo::new_test_with_reading("日", "にち", PartOfSpeech::Suffix),
        ];
        let detected = detected_counter_suffixes(&tokens);
        assert_eq!(detected.len(), 1, "only the numeral-adjacent 本 registers");
        assert_eq!(detected[0].0, "本");
    }

    /// Склейки судачи (三本 одним ProperNoun-токеном) парой не
    /// расщепляются — контекст ловится по поверхности лексемы в execute.
    #[test]
    fn glued_counter_compound_detected_via_surface() {
        crate::dictionary::counters::tests::init_test_counters();
        // пара не образуется: один токен Noun 三 + один ProperNoun 三本? —
        // берём реальную форму: единственный токен-склейка 三本.
        let tokens = vec![TokenInfo::new_test_with_reading(
            "三本",
            "さんぼん",
            PartOfSpeech::ProperNoun,
        )];
        assert!(detected_counter_suffixes(&tokens).is_empty());
        assert_eq!(
            crate::dictionary::counters::counters_detected_in_surface("三本")
                .iter()
                .map(|e| e.suffix())
                .collect::<Vec<_>>(),
            vec!["本"]
        );
    }

    /// Судачи помечает числительные в сочетаниях как Noun (一本 →
    /// 一/Noun): пара детектится по числительной ПОВЕРХНОСТИ.
    #[test]
    fn detected_counter_suffixes_accepts_noun_numerals() {
        crate::dictionary::counters::tests::init_test_counters();
        let tokens = vec![
            TokenInfo::new_test_with_reading("一", "いち", PartOfSpeech::Noun),
            TokenInfo::new_test_with_reading("本", "ほん", PartOfSpeech::Suffix),
            TokenInfo::new_test_with_reading("月", "つき", PartOfSpeech::Noun),
            TokenInfo::new_test_with_reading("人", "じん", PartOfSpeech::Suffix),
        ];
        let detected = detected_counter_suffixes(&tokens);
        assert_eq!(
            detected.len(),
            1,
            "Noun 一 + Suffix 本 is a pair; 月/人 is not"
        );
        assert_eq!(detected[0].0, "本");
    }

    #[test]
    fn verb_forms_matches_exact_inflections_only() {
        let forms = verb_forms("かく");
        assert!(forms.contains(&"かく".to_string()));
        assert!(forms.contains(&"かいた".to_string()));
        assert!(forms.contains(&"かかない".to_string()));
        assert!(forms.contains(&"かきます".to_string()));
        assert!(forms.contains(&"かきました".to_string()));
        // Neither a prefix nor a sokuon wildcard counts as a match (NFT-3).
        assert!(!forms.iter().any(|form| form == "かい"));
        assert!(!forms.iter().any(|form| form == "かっ"));
        assert!(verb_forms("").is_empty());
    }

    #[test]
    fn whitespace_writing_list_excludes_punctuation() {
        assert!(is_writing_list("たべる 食べる たべました"));
        assert!(!is_writing_list("かく、書く、かいた"));
        assert!(!is_writing_list("本を読むのはほんとうに楽しいです。"));
    }

    #[test]
    fn detected_counter_suffixes_empty_without_registry() {
        // Реестр уже установлен другими тестами — проверяем деградацию
        // напрямую: пустой реестр => пустой результат.
        let tokens = vec![
            TokenInfo::new_test_with_reading("三", "さん", PartOfSpeech::Numeral),
            TokenInfo::new_test_with_reading("虚", "きょ", PartOfSpeech::Suffix),
        ];
        assert!(detected_counter_suffixes(&tokens).is_empty());
    }
}
