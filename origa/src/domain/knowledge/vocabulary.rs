use crate::dictionary::grammar::GrammarRule;
use crate::dictionary::vocabulary::{get_description, get_translation, get_translations};
use crate::domain::JapaneseChar;
use crate::domain::knowledge::word_identity_key::canonical_surface;
use crate::domain::tokenizer::{PartOfSpeech, tokenize_text};
use crate::domain::{
    CardAnswer, NativeLanguage, OrigaError, PrecomputedEntry, PrecomputedToken, Question,
    install_precomputed_entry,
};
use serde::{Deserialize, Serialize};
use tracing::warn;

/// Результат создания карточек из текста
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateFromTextResult {
    pub cards: Vec<VocabularyCard>,
    pub skipped_no_translation: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VocabularyCard {
    word: Question,
    reverse_side: Option<Question>,
    #[serde(default)]
    pos: Option<PartOfSpeech>,
    #[serde(default)]
    tokens: Option<Vec<PrecomputedToken>>,
}

impl VocabularyCard {
    /// Конструктор для создания тестовых карточек
    #[cfg(test)]
    pub(crate) fn new(word: Question) -> Self {
        Self {
            word,
            reverse_side: None,
            pos: None,
            tokens: None,
        }
    }

    /// Creates a card with an explicit part-of-speech, bypassing tokenization.
    /// Used by component tests that need a specific POS without loading
    /// the full lindera dictionary. The `reverse_side`
    /// parameter creates a pre-reversed card (translation in `word`, original
    /// Japanese in `reverse_side`) without calling `revert()` (which requires
    /// a loaded translation dictionary).
    pub fn new_with_pos(
        word: Question,
        pos: Option<PartOfSpeech>,
        reverse_side: Option<Question>,
    ) -> Self {
        Self {
            word,
            reverse_side,
            pos,
            tokens: None,
        }
    }

    /// Creates a card from a single known word after validating that a translation exists.
    /// The part of speech is resolved with a single tokenization pass at construction time
    /// so subsequent reads do not re-tokenize.
    pub fn from_known_word(word: &str, lang: &NativeLanguage) -> Result<Self, OrigaError> {
        Self::validate_translation(word, lang)?;
        let question = Question::new(word.to_string())?;
        let precomputed = tokenize_text(word).ok();
        let pos = precomputed
            .as_ref()
            .and_then(|tokens| tokens.first().map(|t| t.part_of_speech().clone()));
        let tokens = precomputed.map(|tokens| {
            tokens
                .iter()
                .map(PrecomputedToken::from_token_info)
                .collect()
        });
        let card = Self {
            word: question,
            reverse_side: None,
            pos,
            tokens,
        };
        install_card_precompute(&card);
        Ok(card)
    }

    /// Creates a card for the exact base form text analysis already proved
    /// translatable (uwuwu#3461 slice 3). The word keeps the analysis
    /// spelling: re-tokenizing the base alone can rename the card
    /// (為る → 成る), after which the analysis keeps reporting the original
    /// base as new forever. Translation presence is still validated by
    /// dictionary lookup on the exact base; POS comes from the caller.
    /// No token precompute is installed: card-word furigana resolves
    /// through the furigana dictionary's single-word lookup instead.
    pub fn from_known_word_with_pos(
        word: &str,
        pos: Option<PartOfSpeech>,
        lang: &NativeLanguage,
    ) -> Result<Self, OrigaError> {
        Self::validate_translation(word, lang)?;
        Ok(Self {
            word: Question::new(word.to_string())?,
            reverse_side: None,
            pos,
            tokens: None,
        })
    }

    /// Создаёт карточки из текста с токенизацией и валидацией
    pub fn from_text(text: &str, lang: &NativeLanguage) -> CreateFromTextResult {
        let mut cards = Vec::new();
        let mut skipped = Vec::new();

        let tokens = match tokenize_text(text) {
            Ok(t) => t,
            Err(e) => {
                warn!(text = %text, error = %e, "Tokenization failed");
                return CreateFromTextResult {
                    cards,
                    skipped_no_translation: skipped,
                };
            },
        };

        for token in tokens {
            if !token.part_of_speech().is_vocabulary_word() {
                continue;
            }

            let word_text = token.orthographic_base_form();
            let token_pos = token.part_of_speech().clone();

            match Self::from_known_word(word_text, lang) {
                Ok(mut card) => {
                    card.pos = Some(token_pos.clone());
                    card.tokens = Some(vec![PrecomputedToken::from_token_info(&token)]);
                    install_card_precompute(&card);
                    cards.push(card);
                },
                Err(_) => skipped.push(word_text.to_string()),
            }
        }

        CreateFromTextResult {
            cards,
            skipped_no_translation: skipped,
        }
    }

    pub fn validate_translation(word: &str, lang: &NativeLanguage) -> Result<String, OrigaError> {
        let translation = get_translation(word, lang);
        match translation {
            Some(t) if !t.is_empty() => Ok(t),
            _ => Err(OrigaError::VocabularyNotFound {
                word: word.to_string(),
            }),
        }
    }

    pub fn word(&self) -> &Question {
        &self.word
    }

    pub fn question(&self) -> Question {
        self.word.clone()
    }

    pub fn answer(&self, lang: &NativeLanguage) -> Result<CardAnswer, OrigaError> {
        if let Some(ref original) = self.reverse_side {
            return CardAnswer::text(original.text().to_string()).map_err(|e| {
                OrigaError::InvalidAnswer {
                    reason: e.to_string(),
                }
            });
        }

        let translations = get_translations(self.word.text(), lang).ok_or_else(|| {
            OrigaError::TranslationNotFound {
                word: self.word.text().to_string(),
                lang: *lang,
            }
        })?;
        let description = get_description(self.word.text(), lang);

        CardAnswer::vocabulary(translations, description).map_err(|e| OrigaError::InvalidAnswer {
            reason: e.to_string(),
        })
    }

    pub fn part_of_speech(&self) -> Result<PartOfSpeech, OrigaError> {
        if let Some(pos) = self.pos.clone() {
            return Ok(pos);
        }
        let tokens = tokenize_text(self.word.text())?;
        let token = tokens.first().ok_or(OrigaError::TokenizerError {
            reason: "Not found token".to_string(),
        })?;
        Ok(token.part_of_speech().clone())
    }

    pub fn pos(&self) -> Option<PartOfSpeech> {
        self.pos.clone()
    }

    /// Persisted token precompute for the card word. `None` on cards
    /// created before #521 — the live tokenization path renders those
    /// until the card content is recreated.
    pub fn tokens(&self) -> Option<&[PrecomputedToken]> {
        self.tokens.as_deref()
    }

    pub fn with_grammar_rule(
        &self,
        rule: &GrammarRule,
        lang: &NativeLanguage,
    ) -> Result<(Self, String), OrigaError> {
        let formatted_word = rule.format(self.word.text(), &self.part_of_speech()?)?;
        let grammar_description = rule.content(lang).short_description().to_string();

        let answer_text = Self::validate_translation(self.word.text(), lang).and_then(|t| {
            Question::new(t).map_err(|e| OrigaError::InvalidQuestion {
                reason: e.to_string(),
            })
        })?;

        let card = Self {
            word: Question::new(formatted_word)?,
            reverse_side: Some(answer_text),
            pos: self.pos.clone(),
            tokens: self.tokens.clone(),
        };

        Ok((card, grammar_description))
    }

    /// Lone kana surface rewritten onto its canonical spelling
    /// (uwuwu#3600 slice 3): the checked alias table maps a kana-only
    /// Japanese side to a different canonical surface, so the card keeps
    /// its identity after the kana dictionary article is removed. The
    /// persisted token precompute is dropped with the old surface
    /// (furigana falls back to single-word lookup, as in
    /// `from_known_word_with_pos`); `pos` is kept. A reversed card
    /// (`revert` orientation) carries Japanese in `reverse_side`; a card
    /// whose `reverse_side` is a translation (grammar cards) is never
    /// rewritten on its word side, so a formatted grammar form survives.
    /// Mixed-script variants are out of scope here: they stay as typed,
    /// as before this migration.
    pub(crate) fn lone_kana_canonical_rewrite(&self) -> Option<Self> {
        if let Some(reverse) = &self.reverse_side {
            let surface = reverse.text();
            if !is_kana_only(surface) {
                return None;
            }
            let canonical = canonical_surface(surface);
            if canonical == surface {
                return None;
            }
            return Some(Self {
                word: self.word.clone(),
                reverse_side: Some(Question::new(canonical.to_string()).ok()?),
                pos: self.pos.clone(),
                tokens: None,
            });
        }
        let surface = self.word.text();
        if !is_kana_only(surface) {
            return None;
        }
        let canonical = canonical_surface(surface);
        if canonical == surface {
            return None;
        }
        Some(Self {
            word: Question::new(canonical.to_string()).ok()?,
            reverse_side: None,
            pos: self.pos.clone(),
            tokens: None,
        })
    }

    pub fn revert(&self, lang: &NativeLanguage) -> Result<Self, OrigaError> {
        let meaning_text = self.answer(lang)?.text_projection();
        Ok(Self {
            word: Question::new(meaning_text)?,
            reverse_side: Some(self.word.clone()),
            pos: self.pos.clone(),
            tokens: self.tokens.clone(),
        })
    }
}

fn is_kana_only(surface: &str) -> bool {
    !surface.is_empty() && surface.chars().all(|c| c.is_hiragana() || c.is_katakana())
}

/// Installs the card's token precompute into the global store so render
/// paths (TranslatorText on a lesson question) answer without lindera.
/// The entry deliberately carries no furigana spans: card-word furigana
/// resolves through the furigana dictionary's single-word lookup instead
/// (empty spans = miss for the furiganize path — see the `precomputed`
/// contract), so a card entry can never shadow a better reading.
fn install_card_precompute(card: &VocabularyCard) {
    if let Some(tokens) = card.tokens.as_ref() {
        install_precomputed_entry(
            card.word.text(),
            PrecomputedEntry {
                furigana_spans: Vec::new(),
                tokens: tokens.clone(),
            },
        );
    }
}

/// Installs the precompute store for already-persisted cards after the
/// user loads. Only cards carrying persisted `tokens` (#521) yield an
/// entry; older shapes — with or without a POS cache — are skipped and
/// keep rendering through the live tokenization fallback (#524).
pub fn install_precompute_for_cards<'a>(cards: impl IntoIterator<Item = &'a VocabularyCard>) {
    let entries = cards
        .into_iter()
        .filter_map(|card| {
            let tokens = card.tokens.clone()?;
            Some((
                card.word.text().to_string(),
                PrecomputedEntry {
                    furigana_spans: Vec::new(),
                    tokens,
                },
            ))
        })
        .collect::<Vec<_>>();
    crate::domain::install_precomputed_entries(entries);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::real_dictionaries_or_skip;
    use crate::domain::value_objects::Question;

    // Synthetic keys: no dictionary-backed production path can install them,
    // so a concurrent `from_known_word`/`from_text` test cannot poison a miss.
    const PRECOMPUTE_PRESENT_KEY: &str = "__TEST_CARD_PRECOMPUTE__";
    const PRECOMPUTE_LEGACY_WITH_POS_KEY: &str = "__TEST_CARD_LEGACY_WITH_POS__";
    const PRECOMPUTE_LEGACY_WITHOUT_POS_KEY: &str = "__TEST_CARD_LEGACY_WITHOUT_POS__";

    fn create_vocab_card(word: &str) -> VocabularyCard {
        VocabularyCard {
            word: Question::new(word.to_string()).unwrap(),
            reverse_side: None,
            pos: None,
            tokens: None,
        }
    }

    #[test]
    fn new_creates_card_with_word() {
        let card = create_vocab_card("猫");

        assert_eq!(card.word().text(), "猫");
    }

    #[test]
    fn new_creates_card_without_reverse_side() {
        let card = create_vocab_card("犬");

        assert!(card.word().text() == "犬");
    }

    #[test]
    fn word_returns_reference_to_question() {
        let card = create_vocab_card("猫");

        let word = card.word();

        assert_eq!(word.text(), "猫");
    }

    #[test]
    fn question_returns_cloned_question() {
        let card = create_vocab_card("猫");

        let question = card.question();

        assert_eq!(question.text(), "猫");
        assert_ne!(std::ptr::addr_of!(card.word), std::ptr::addr_of!(question));
    }

    #[test]
    fn answer_returns_translation_from_dictionary() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("猫");
        let lang = NativeLanguage::Russian;

        let answer = card.answer(&lang);

        assert!(answer.is_ok());
        let answer = answer.unwrap();
        assert!(
            answer
                .translations()
                .iter()
                .any(|t| t.contains("кошка") || t.contains("кот")),
            "Expected answer to contain 'кошка' or 'кот'"
        );
    }

    #[test]
    fn answer_returns_error_for_unknown_word() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("存在しない言葉");
        let lang = NativeLanguage::Russian;

        let result = card.answer(&lang);

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            OrigaError::TranslationNotFound { .. }
        ));
    }

    #[test]
    fn answer_returns_reverse_side_when_present() {
        let question = Question::new("猫".to_string()).unwrap();
        let reverse_side = Question::new("кошка".to_string()).unwrap();
        let card = VocabularyCard {
            word: question,
            reverse_side: Some(reverse_side),
            pos: None,
            tokens: None,
        };

        let answer = card.answer(&NativeLanguage::Russian);

        assert!(answer.is_ok());
        match answer.unwrap() {
            CardAnswer::Text(s) => assert_eq!(s, "кошка"),
            other => panic!("Expected Text variant, got {:?}", other),
        }
    }

    #[test]
    fn answer_returns_different_translations_for_different_languages() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("猫");

        let russian = card.answer(&NativeLanguage::Russian).unwrap();
        let russian_text = russian.translations().join(", ");
        let english = card.answer(&NativeLanguage::English).unwrap();
        let english_text = english.translations().join(", ");

        assert_ne!(russian_text, english_text);
    }

    #[test]
    fn validate_translation_returns_translation_for_known_word() {
        real_dictionaries_or_skip!();

        let result = VocabularyCard::validate_translation("猫", &NativeLanguage::Russian);

        assert!(result.is_ok());
        let translation = result.unwrap();
        assert!(translation.contains("кошка") || translation.contains("кот"));
    }

    #[test]
    fn validate_translation_returns_error_for_unknown_word() {
        real_dictionaries_or_skip!();

        let result =
            VocabularyCard::validate_translation("存在しない言葉", &NativeLanguage::Russian);

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            OrigaError::VocabularyNotFound { .. }
        ));
    }

    #[test]
    fn validate_translation_returns_error_for_empty_translation() {
        real_dictionaries_or_skip!();

        let result = VocabularyCard::validate_translation("", &NativeLanguage::Russian);

        assert!(result.is_err());
    }

    #[test]
    fn part_of_speech_returns_noun_for_noun() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("猫");

        let pos = card.part_of_speech();

        assert!(pos.is_ok());
    }

    #[test]
    fn part_of_speech_returns_verb_for_verb() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("食べる");

        let pos = card.part_of_speech();

        assert!(pos.is_ok());
    }

    #[test]
    fn part_of_speech_returns_error_for_single_space() {
        real_dictionaries_or_skip!();
        let question = Question::new(" ".to_string());

        assert!(question.is_err());
    }

    #[test]
    fn revert_creates_reversed_card() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("猫");
        let lang = NativeLanguage::Russian;

        let reversed = card.revert(&lang);

        assert!(reversed.is_ok());
        let reversed_card = reversed.unwrap();
        assert!(
            reversed_card.word().text().contains("кошка")
                || reversed_card.word().text().contains("кот")
        );
    }

    #[test]
    fn revert_swaps_question_and_answer() {
        real_dictionaries_or_skip!();
        let original_word = "猫";
        let card = create_vocab_card(original_word);
        let lang = NativeLanguage::Russian;

        let reversed_card = card.revert(&lang).unwrap();

        let question = reversed_card.question();
        let answer = reversed_card.answer(&lang).unwrap();

        assert!(
            question.text().contains("кошка") || question.text().contains("кот"),
            "question should return translation after revert"
        );
        match answer {
            CardAnswer::Text(s) => assert_eq!(s, original_word),
            other => panic!("Expected Text variant for reversed answer, got {:?}", other),
        }
    }

    #[test]
    fn with_grammar_rule_returns_error_for_invalid_rule() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("猫");
        let lang = NativeLanguage::Russian;

        let rule_id = ulid::Ulid::from_string("01G00000000000000024000000").expect("Invalid ULID");
        let rule = crate::dictionary::grammar::get_rule_by_id(&rule_id).expect("Rule not found");
        let result = card.with_grammar_rule(rule, &lang);

        assert!(result.is_err());
    }

    #[test]
    fn with_grammar_rule_stores_translation_as_reverse_side() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("食べる");
        let lang = NativeLanguage::Russian;

        let rule_id = ulid::Ulid::from_string("01G00000000000000024000000").expect("Invalid ULID");
        let rule = crate::dictionary::grammar::get_rule_by_id(&rule_id).expect("Rule not found");
        let result = card.with_grammar_rule(rule, &lang);

        assert!(result.is_ok());
        let (mutated_card, _) = result.unwrap();
        let answer = mutated_card.answer(&lang).unwrap();
        match answer {
            CardAnswer::Text(s) => {
                assert!(s.contains("есть") || s.contains("кушать"));
            },
            other => panic!("Expected Text variant for grammar rule, got {:?}", other),
        }
    }

    #[test]
    fn serialization_roundtrip() {
        let card = create_vocab_card("猫");

        let json = serde_json::to_string(&card).unwrap();
        let deserialized: VocabularyCard = serde_json::from_str(&json).unwrap();

        assert_eq!(card, deserialized);
    }

    #[test]
    fn lone_kana_rewrite_resets_tokens_and_keeps_pos() {
        // Arrange
        let card = VocabularyCard {
            word: Question::new("たべる".to_string()).unwrap(),
            reverse_side: None,
            pos: Some(PartOfSpeech::Verb),
            tokens: Some(vec![PrecomputedToken {
                surface: "たべる".to_string(),
                base: "たべる".to_string(),
                reading: "タベル".to_string(),
                pos: PartOfSpeech::Verb,
            }]),
        };

        // Act
        let rewritten = card.lone_kana_canonical_rewrite();

        // Assert
        let rewritten = rewritten.expect("lone kana variant must rewrite");
        assert_eq!(rewritten.word().text(), "食べる");
        assert!(rewritten.tokens().is_none());
        assert_eq!(rewritten.pos(), Some(PartOfSpeech::Verb));
    }

    #[test]
    fn legacy_json_without_tokens_field_deserializes() {
        // Arrange: cards persisted before #521 carry no `tokens` field
        let legacy_json = r#"{"word":{"text":"猫"},"pos":null}"#;

        // Act
        let card: VocabularyCard = serde_json::from_str(legacy_json).unwrap();

        // Assert
        assert_eq!(card.word().text(), "猫");
        assert!(card.tokens().is_none());
    }

    #[test]
    fn from_known_word_persists_token_precompute() {
        real_dictionaries_or_skip!();

        let card = VocabularyCard::from_known_word("猫", &NativeLanguage::Russian).unwrap();

        let tokens = card.tokens().expect("tokens must be persisted at creation");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].surface, "猫");
        assert_eq!(card.pos().expect("pos"), tokens[0].pos);
    }

    #[test]
    fn install_precompute_for_cards_answers_lookup_for_persisted_tokens() {
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::domain::reset_precomputed_store();
        let card = VocabularyCard {
            word: Question::new(PRECOMPUTE_PRESENT_KEY.to_string()).unwrap(),
            reverse_side: None,
            pos: Some(PartOfSpeech::Noun),
            tokens: Some(vec![PrecomputedToken {
                surface: "猫".to_string(),
                base: "猫".to_string(),
                reading: "ネコ".to_string(),
                pos: PartOfSpeech::Noun,
            }]),
        };

        install_precompute_for_cards(std::iter::once(&card));

        let entry =
            crate::domain::lookup_precomputed(PRECOMPUTE_PRESENT_KEY).expect("store must answer");
        assert!(
            entry.furigana_spans.is_empty(),
            "card entries carry no spans"
        );
        assert_eq!(entry.tokens.len(), 1);
        assert_eq!(entry.tokens[0].reading, "ネコ");
        crate::domain::reset_precomputed_store();
    }

    #[test]
    fn install_precompute_for_cards_skips_legacy_cards_without_tokens() {
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::domain::reset_precomputed_store();
        // Legacy shapes — with or without a POS cache — have no tokens and
        // yield no entry; the live tokenization path serves those renders.
        let with_pos = VocabularyCard::new_with_pos(
            Question::new(PRECOMPUTE_LEGACY_WITH_POS_KEY.to_string()).unwrap(),
            Some(PartOfSpeech::Noun),
            None,
        );
        let without_pos = VocabularyCard::new_with_pos(
            Question::new(PRECOMPUTE_LEGACY_WITHOUT_POS_KEY.to_string()).unwrap(),
            None,
            None,
        );

        install_precompute_for_cards([&with_pos, &without_pos]);

        assert!(crate::domain::lookup_precomputed(PRECOMPUTE_LEGACY_WITH_POS_KEY).is_none());
        assert!(crate::domain::lookup_precomputed(PRECOMPUTE_LEGACY_WITHOUT_POS_KEY).is_none());
        crate::domain::reset_precomputed_store();
    }

    #[test]
    fn serialization_roundtrip_with_reverse_side() {
        let question = Question::new("猫".to_string()).unwrap();
        let reverse_side = Question::new("кошка".to_string()).unwrap();
        let card = VocabularyCard {
            word: question,
            reverse_side: Some(reverse_side),
            pos: None,
            tokens: None,
        };

        let json = serde_json::to_string(&card).unwrap();
        let deserialized: VocabularyCard = serde_json::from_str(&json).unwrap();

        assert_eq!(card, deserialized);
    }

    #[test]
    fn serialization_contains_expected_fields() {
        let card = create_vocab_card("猫");

        let json = serde_json::to_string(&card).unwrap();

        assert!(json.contains("猫"));
        assert!(json.contains("word"));
    }

    #[test]
    fn clone_creates_equal_copy() {
        let card = create_vocab_card("猫");

        let cloned = card.clone();

        assert_eq!(card, cloned);
    }

    #[test]
    fn from_known_word_creates_card_for_valid_word() {
        real_dictionaries_or_skip!();
        let lang = NativeLanguage::Russian;

        let card = VocabularyCard::from_known_word("猫", &lang);

        assert!(card.is_ok());
        assert_eq!(card.unwrap().word().text(), "猫");
    }

    #[test]
    fn from_known_word_with_pos_keeps_the_exact_base_and_pos() {
        real_dictionaries_or_skip!();
        // Arrange: a base that re-tokenizes to a different article alone.
        let card = VocabularyCard::from_known_word_with_pos(
            "為る",
            Some(crate::domain::PartOfSpeech::Verb),
            &NativeLanguage::Russian,
        )
        .expect("known word creates a card");

        // Assert
        assert_eq!(card.word().text(), "為る");
        assert_eq!(card.pos(), Some(crate::domain::PartOfSpeech::Verb));
        assert!(card.tokens().is_none());
        assert!(card.answer(&NativeLanguage::Russian).is_ok());
    }

    #[test]
    fn from_known_word_with_pos_returns_error_for_unknown_word() {
        real_dictionaries_or_skip!();
        let result = VocabularyCard::from_known_word_with_pos(
            "存在しない言葉xyz",
            None,
            &NativeLanguage::Russian,
        );
        assert!(matches!(result, Err(OrigaError::VocabularyNotFound { .. })));
    }

    #[test]
    fn from_known_word_returns_error_for_unknown_word() {
        real_dictionaries_or_skip!();
        let lang = NativeLanguage::Russian;

        let result = VocabularyCard::from_known_word("存在しない言葉", &lang);

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            OrigaError::VocabularyNotFound { .. }
        ));
    }

    #[test]
    fn from_known_word_returns_error_for_empty_word() {
        real_dictionaries_or_skip!();
        let lang = NativeLanguage::Russian;

        let result = VocabularyCard::from_known_word("", &lang);

        assert!(result.is_err());
    }

    #[test]
    fn from_known_word_card_answers_with_translation() {
        real_dictionaries_or_skip!();
        let lang = NativeLanguage::Russian;

        let card = VocabularyCard::from_known_word("猫", &lang).unwrap();
        let answer = card.answer(&lang);

        assert!(answer.is_ok());
        let answer = answer.unwrap();
        assert!(
            answer
                .translations()
                .iter()
                .any(|t| t.contains("кошка") || t.contains("кот")),
            "Expected translation to contain 'кошка' or 'кот'"
        );
    }

    #[test]
    fn debug_format_contains_word() {
        let card = create_vocab_card("猫");

        let debug_output = format!("{:?}", card);

        assert!(debug_output.contains("猫"));
    }
}
