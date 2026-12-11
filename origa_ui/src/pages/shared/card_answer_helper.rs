use origa::domain::{Card, CardAnswer, NativeLanguage};

/// Extract plain-text representation of a card answer for display
/// (search, metrics, card lists).
///
/// Returns `translations.join(", ")` for Vocabulary,
/// text for Text, or an empty string on error.
pub fn format_answer_text(card: &Card, lang: &NativeLanguage) -> String {
    match card.answer(lang) {
        Ok(answer) => answer.text_projection(),
        Err(_) => String::new(),
    }
}

/// Extract translations + description for WordTranslations component.
///
/// Returns `(translations, description)` for Vocabulary,
/// `(vec![text], None)` for Text, or `(vec![], None)` on error.
pub fn format_answer_parts(card: &Card, lang: &NativeLanguage) -> (Vec<String>, Option<String>) {
    match card.answer(lang) {
        Ok(CardAnswer::Vocabulary {
            translations,
            description,
        }) => (translations, description),
        Ok(other) => (vec![other.text_projection()], None),
        Err(_) => (vec![], None),
    }
}

/// Split a corpus gloss glued with « - » into separate senses
/// (uwuwu#2265): «- книга - страница (листа, книги) - основа» →
/// [`книга`, `страница (листа, книги)`, `основа`]. Only the spaced
/// separator « - » splits, so a hyphen inside a word («well-known»)
/// stays intact; a leading hyphen of the first sense is stripped and
/// empty pieces are dropped. A gloss without the separator yields one
/// sense (itself, minus a leading hyphen).
pub fn split_gloss_senses(meaning: &str) -> Vec<String> {
    meaning
        .split(" - ")
        .map(|piece| piece.trim().trim_start_matches('-').trim())
        .filter(|piece| !piece.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::{Question, VocabularyCard};

    #[test]
    fn answer_parts_reversed_vocab_returns_reverse_side() {
        // reverse_side answers bypass the translation dictionary entirely.
        let vocab = VocabularyCard::new_with_pos(
            Question::new("cat".to_string()).unwrap(),
            None,
            Some(Question::new("ねこ".to_string()).unwrap()),
        );
        let card = Card::Vocabulary(vocab);
        let (translations, description) = format_answer_parts(&card, &NativeLanguage::Russian);
        assert_eq!(translations, vec!["ねこ".to_string()]);
        assert_eq!(description, None);
    }

    #[test]
    fn gloss_senses_split_hyphen_glued_fixture() {
        // Corpus fixture shape (本, audit uwuwu#2247 frame).
        let senses = split_gloss_senses("- книга - страница (листа, книги) - основа - корень");
        assert_eq!(
            senses,
            vec![
                "книга".to_string(),
                "страница (листа, книги)".to_string(),
                "основа".to_string(),
                "корень".to_string(),
            ]
        );
        assert!(senses.iter().all(|s| !s.starts_with('-')));
    }

    #[test]
    fn gloss_senses_single_sense_and_inner_hyphen_stay_intact() {
        assert_eq!(split_gloss_senses("книга"), vec!["книга".to_string()]);
        assert_eq!(
            split_gloss_senses("- well-known"),
            vec!["well-known".to_string()]
        );
        assert!(split_gloss_senses("").is_empty());
        assert!(split_gloss_senses("- ").is_empty());
    }

    #[test]
    fn answer_text_reversed_vocab_returns_reverse_side() {
        let vocab = VocabularyCard::new_with_pos(
            Question::new("cat".to_string()).unwrap(),
            None,
            Some(Question::new("ねこ".to_string()).unwrap()),
        );
        let card = Card::Vocabulary(vocab);
        assert_eq!(format_answer_text(&card, &NativeLanguage::English), "ねこ");
    }

    // NOTE: a kanji-card case is not testable here — `KanjiCard::new`
    // itself requires the kradfile dictionary, so there is no dictionary-
    // free kanji fixture. Kanji degradation paths are covered where the
    // dictionary is initialised (origa crate integration tests).
}
