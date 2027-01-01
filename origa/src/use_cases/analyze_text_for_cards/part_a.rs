//! Part of `analyze_text_for_cards.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Пары соседних токенов «числительное → счётный суффикс»: (суффикс,
/// чтение). Только суффиксы из загруженного реестра счётчиков.
pub(crate) fn detected_counter_suffixes(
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
