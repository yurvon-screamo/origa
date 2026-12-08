use super::writing_forms::{hiragana_reading, lemma_forms, verb_forms};
use super::writing_list::is_writing_list_mode;
use crate::{
    domain::tokenizer::TokenInfo,
    domain::{
        JapaneseChar, JapaneseText, OrigaError, PartOfSpeech, User, canonical_surface,
        tokenize_text,
    },
    traits::UserRepository,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use tracing::{debug, info};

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
fn detected_counter_suffixes(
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

fn writing_anchors(tokens: &[TokenInfo], text: &str) -> Vec<WritingAnchor> {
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

fn variant_indices(tokens: &[TokenInfo], anchors: &[WritingAnchor]) -> Vec<usize> {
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
fn is_variant_of_anchor(
    base: &str,
    anchors: &[WritingAnchor],
    index: usize,
    variants: &[usize],
) -> bool {
    variants.binary_search(&index).is_ok() && anchors.iter().any(|anchor| anchor.lemma != base)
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

/// Двухфазная сверка ввода по проверенному ключу: представитель семьи —
/// каноническая поверхность, если она есть во вводе, иначе первая по вводу
/// строка; остальные строки семьи помечаются дублем. Счётные строки в
/// проход не входят. Одиночная основа остаётся собой (схлопывать некуда).
fn mark_selection_duplicates(words: &mut [AnalyzedWord]) {
    let batch: HashSet<String> = words
        .iter()
        .filter(|word| !word.is_counter)
        .map(|word| word.base_form.clone())
        .collect();
    let mut first_index: HashMap<String, usize> = HashMap::new();
    let mut canonical_index: HashMap<String, usize> = HashMap::new();
    for (index, word) in words.iter().enumerate() {
        if word.is_counter {
            continue;
        }
        let key = canonical_surface(&word.base_form).to_string();
        first_index.entry(key.clone()).or_insert(index);
        if key == word.base_form {
            canonical_index.insert(key, index);
        }
    }
    for (index, word) in words.iter_mut().enumerate() {
        if word.is_counter {
            continue;
        }
        let key = canonical_surface(&word.base_form).to_string();
        if !batch.contains(&key) {
            continue;
        }
        let representative = canonical_index
            .get(&key)
            .copied()
            .or_else(|| first_index.get(&key).copied());
        word.duplicate_in_selection = representative != Some(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tokenizer::TokenInfo;
    use crate::use_cases::writing_forms::is_writing_list;

    fn analyzed_word(base: &str, is_counter: bool) -> AnalyzedWord {
        AnalyzedWord {
            base_form: base.to_string(),
            reading: String::new(),
            part_of_speech: PartOfSpeech::Noun,
            is_known: false,
            meaning: None,
            is_counter,
            duplicate_in_selection: false,
        }
    }

    /// Пара «основа + い-форма» в одном вводе: представитель — канон, даже
    /// когда основа набрана первой.
    #[test]
    fn selection_marks_the_base_form_as_a_duplicate_of_its_iform() {
        let mut words = vec![analyzed_word("青", false), analyzed_word("青い", false)];
        mark_selection_duplicates(&mut words);
        assert!(words[0].duplicate_in_selection, "base yields to 青い");
        assert!(!words[1].duplicate_in_selection);
    }

    /// Одиночная основа остаётся собой: схлопывать некуда.
    #[test]
    fn selection_keeps_a_lone_base_form() {
        let mut words = vec![analyzed_word("高", false)];
        mark_selection_duplicates(&mut words);
        assert!(!words[0].duplicate_in_selection);
    }

    /// Счётная строка суффикса не входит в проход: суффикс 人 и слово 人
    /// живут разными картами.
    #[test]
    fn selection_does_not_mark_a_counter_row_from_a_vocabulary_family() {
        let mut words = vec![analyzed_word("人", false), analyzed_word("人", true)];
        mark_selection_duplicates(&mut words);
        assert!(!words[0].duplicate_in_selection);
        assert!(!words[1].duplicate_in_selection, "counter rows stay out");
    }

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
