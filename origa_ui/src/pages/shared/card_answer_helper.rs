use origa::domain::{Card, CardAnswer, NativeLanguage, OrigaError};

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

/// Text of a ready domain answer, or the fallback when the answer is not
/// available (uwuwu#3102). `text_projection()` already joins the vocabulary
/// translations with ", ", so callers stop taking the answer apart by hand.
pub fn answer_text_or(
    answer: Result<CardAnswer, OrigaError>,
    fallback: impl FnOnce() -> String,
) -> String {
    answer
        .map(|a| a.text_projection())
        .unwrap_or_else(|_| fallback())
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

/// Split a corpus gloss into separate senses (uwuwu#2265).
///
/// The dictionary glues translations as bullet lines
/// («- книга\n- страница (листа, книги)\n- основа» — see
/// `dictionary::vocabulary` `bullets()`), and older/other sources use
/// the spaced separator « - ». Both forms split here; a hyphen inside
/// a word («well-known») stays intact because neither separator
/// matches it. The leading bullet hyphen of each piece is stripped
/// and empty pieces are dropped. A gloss without a separator yields
/// one sense (itself, minus a leading hyphen).
pub fn split_gloss_senses(meaning: &str) -> Vec<String> {
    meaning
        .split('\n')
        .flat_map(|line| line.split(" - "))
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
    fn answer_text_or_projects_or_falls_back() {
        let vocab = VocabularyCard::new_with_pos(
            Question::new("cat".to_string()).unwrap(),
            None,
            Some(Question::new("ねこ".to_string()).unwrap()),
        );
        let card = Card::Vocabulary(vocab);
        let lang = NativeLanguage::English;
        assert_eq!(
            answer_text_or(card.answer(&lang), || "fallback".to_string()),
            "ねこ"
        );
        let missing = Err::<CardAnswer, OrigaError>(OrigaError::CurrentUserNotExist);
        assert_eq!(
            answer_text_or(missing, || "fallback".to_string()),
            "fallback"
        );
    }

    #[test]
    fn gloss_senses_split_bullet_lines_and_spaced_hyphens() {
        // Real corpus shape: dictionary bullet lines (本, uwuwu#2247).
        let expected = vec![
            "книга".to_string(),
            "страница (листа, книги)".to_string(),
            "основа".to_string(),
            "корень".to_string(),
        ];
        let senses = split_gloss_senses("- книга\n- страница (листа, книги)\n- основа\n- корень");
        assert_eq!(senses, expected);
        assert!(senses.iter().all(|s| !s.starts_with('-')));
        // Spaced-hyphen form splits the same way.
        let senses = split_gloss_senses("- книга - страница (листа, книги) - основа - корень");
        assert_eq!(senses, expected);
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
    fn gloss_senses_mixed_separator_forms_and_empty_pieces() {
        // Mixed corpus shapes in one gloss: spaced hyphens on one line,
        // bullet lines after — both cut, empties dropped (uwuwu#2265).
        assert_eq!(
            split_gloss_senses("- книга - страница (листа, книги)\n- основа"),
            vec!["книга", "страница (листа, книги)", "основа"]
        );
        assert_eq!(
            split_gloss_senses("- книга\n\n- страница\n- "),
            vec!["книга", "страница"]
        );
        // Leading/trailing whitespace around a lone sense is trimmed.
        assert_eq!(split_gloss_senses("  книга  "), vec!["книга"]);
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
