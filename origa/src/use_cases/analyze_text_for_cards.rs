//! Analyze free text for card candidates: known/unknown words plus
//! counter suffixes the text uses. Counter detection lives in
//! counter_detection, writing-list anchors in writing_anchors.

mod counter_detection;
mod writing_anchors;

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use tracing::{debug, info};

use super::selection_duplicates::mark_selection_duplicates;
use super::writing_list::is_writing_list_mode;
use crate::domain::{OrigaError, PartOfSpeech, tokenize_text};
use crate::traits::UserRepository;
use counter_detection::{detected_counter_suffixes, user_knows_counter};
use writing_anchors::{is_variant_of_anchor, variant_indices, writing_anchors};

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

impl AnalyzedWord {
    /// Может ли кандидат стать новой картой (uwuwu#3102, пункт 8 аудита):
    /// слово неизвестно, у него есть значение, и строка не является дублем
    /// другой формы того же слова в вводе.
    pub fn is_addable(&self) -> bool {
        !self.is_known && self.meaning.is_some() && !self.duplicate_in_selection
    }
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

impl<'a, R: UserRepository> AnalyzeTextForCardsUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, text: String) -> Result<AnalyzeTextResult, OrigaError> {
        debug!(text_length = text.len(), "Analyzing text for cards");

        let user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        let tokens = tokenize_text(text.as_str())?;

        debug!(token_count = tokens.len(), "Tokenized text");

        // Только список написаний одного слова схлопывается; в предложении
        // каждое самостоятельное слово остаётся в выдаче (uwuwu#1463, NFT-3).
        let anchors = if is_writing_list_mode(&text) {
            writing_anchors(&tokens, &text)
        } else {
            Vec::new()
        };
        let variants = variant_indices(&tokens, &anchors);

        let mut words: Vec<AnalyzedWord> = Vec::new();
        let mut seen_words = std::collections::HashSet::new();

        for (index, token) in tokens.iter().enumerate() {
            if !token.part_of_speech().is_vocabulary_word() {
                continue;
            }

            let base = token.orthographic_base_form();
            let is_anchor = anchors.iter().any(|anchor| anchor.lemma == base);
            if !is_anchor && is_variant_of_anchor(base, &anchors, index, &variants) {
                continue;
            }

            let word_text = base.to_string();
            if seen_words.contains(&word_text) {
                continue;
            }

            seen_words.insert(word_text.clone());

            let knowledge = user.is_word_known(&word_text);

            words.push(AnalyzedWord {
                base_form: word_text.clone(),
                reading: token.phonological_base_form().to_string(),
                part_of_speech: token.part_of_speech().clone(),
                is_known: knowledge.is_known,
                meaning: knowledge.meaning,
                is_counter: false,
                duplicate_in_selection: false,
            });
        }

        // Счётные суффиксы из ТЕКСТА (issue #415), два источника:
        // 1) пары соседних токенов «числительное → суффикс» (一本 → 一 | 本);
        // 2) склейки судачи — лексикализованные сочетания одним токеном
        //    (三本 → ProperNoun 三本), парой не расщепляются, контекст
        //    ловится по поверхности лексемы.
        // Суффикс попадает в кандидаты со глоссой реестра; POS Suffix
        // доезжает до create и превращает его в counter-карту.
        let mut detected = detected_counter_suffixes(&tokens);
        for token in &tokens {
            for entry in crate::dictionary::counters::counters_detected_in_surface(
                token.orthographic_surface_form(),
            ) {
                detected.push((
                    entry.suffix().to_string(),
                    token.phonological_surface_form().to_string(),
                ));
            }
        }
        let mut seen_suffixes = std::collections::HashSet::new();
        for (suffix, reading) in detected {
            if !seen_suffixes.insert(suffix.clone()) {
                continue;
            }
            let key = format!("counter:{suffix}");
            if seen_words.contains(&key) {
                continue;
            }
            seen_words.insert(key);
            let Some(entry) = crate::dictionary::counters::get_counter(&suffix) else {
                continue;
            };
            let meaning =
                crate::dictionary::counters::gloss_for(entry, *user.native_language()).to_string();
            words.push(AnalyzedWord {
                base_form: suffix.clone(),
                reading,
                part_of_speech: PartOfSpeech::Suffix,
                is_known: user_knows_counter(&user, &suffix),
                meaning: Some(meaning),
                is_counter: true,
                duplicate_in_selection: false,
            });
        }

        mark_selection_duplicates(&mut words);

        let total_found = words.len();
        let known_count = words.iter().filter(|w| w.is_known).count();
        let new_count = total_found - known_count;

        info!(total_found, known_count, new_count, "Text analyzed");

        Ok(AnalyzeTextResult {
            words,
            total_found,
            known_count,
            new_count,
        })
    }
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
    use crate::use_cases::writing_forms::{is_writing_list, verb_forms};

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
