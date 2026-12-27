use crate::i18n::*;
use crate::pages::lesson::card_type::CardType;
use crate::pages::shared::answer_text_or;
use origa::domain::{Card as DomainCard, NativeLanguage, StudyCard, scoring_queue};
use ulid::Ulid;

#[derive(Clone)]
pub(super) struct ScoringCard {
    pub card_id: Ulid,
    pub question: String,
    pub answer: String,
    /// On/kun readings rendered alongside the answer for kanji cards so the
    /// user can decide whether they recognise the kanji without the question
    /// area giving the reading away as furigana. `None` for non-kanji cards.
    pub readings: Option<String>,
    pub card_type: CardType,
}

fn format_kanji_readings(card: &origa::domain::KanjiCard, locale: Locale) -> Option<String> {
    let on = card.on_readings();
    let kun = card.kun_readings();
    if on.is_empty() && kun.is_empty() {
        return None;
    }
    let on_label = td_string!(locale, onboarding.scoring.reading_on);
    let kun_label = td_string!(locale, onboarding.scoring.reading_kun);
    let mut parts: Vec<String> = Vec::new();
    if !on.is_empty() {
        parts.push(format!("{}: {}", on_label, on.join(", ")));
    }
    if !kun.is_empty() {
        parts.push(format!("{}: {}", kun_label, kun.join(", ")));
    }
    Some(parts.join(" | "))
}

pub(super) fn extract_card_data(
    study_card: &StudyCard,
    lang: &NativeLanguage,
    locale: Locale,
) -> ScoringCard {
    let card_id = *study_card.card_id();
    let no_translation = || td_string!(locale, common.no_translation).to_string();
    match study_card.card() {
        DomainCard::Vocabulary(v) => ScoringCard {
            card_id,
            question: v.word().text().to_string(),
            answer: answer_text_or(v.answer(lang), no_translation),
            readings: None,
            card_type: CardType::Vocabulary,
        },
        DomainCard::Kanji(k) => ScoringCard {
            card_id,
            question: k.kanji().text().to_string(),
            answer: answer_text_or(k.description(lang), no_translation),
            readings: format_kanji_readings(k, locale),
            card_type: CardType::Kanji,
        },
        DomainCard::Grammar(g) => ScoringCard {
            card_id,
            question: g
                .pattern(lang)
                .ok()
                .map(|q| q.text().to_string())
                .unwrap_or_default(),
            answer: answer_text_or(g.description(lang), no_translation),
            readings: None,
            card_type: CardType::Grammar,
        },
        DomainCard::Phrase(p) => ScoringCard {
            card_id,
            question: p.question().unwrap_or_default(),
            answer: p.answer(lang).unwrap_or_else(no_translation),
            readings: None,
            card_type: CardType::Phrase,
        },
        // Счётный суффикс (issue #415): вопрос — знак, ответ — глосс
        // реестра в локали юзера (fallback EN).
        DomainCard::Counter(c) => ScoringCard {
            card_id,
            question: c.suffix().to_string(),
            answer: answer_text_or(c.answer(lang), no_translation),
            readings: None,
            card_type: CardType::Counter,
        },
        // Пример (#528 v3): в скоринг онбординга не попадает (свои слоты
        // в теле урока); ветка — exhaustiveness.
        DomainCard::Example(e) => ScoringCard {
            card_id,
            question: e.word().to_string(),
            answer: no_translation(),
            readings: None,
            card_type: CardType::Example,
        },
    }
}

/// Builds the display cards of the onboarding scoring queue. Which cards
/// enter and in what order is decided by the domain
/// [`origa::domain::scoring_queue`]; this function only projects each card
/// into its question, answer and readings.
pub(super) fn build_scoring_cards(
    study_cards: &std::collections::HashMap<Ulid, StudyCard>,
    lang: &NativeLanguage,
    locale: Locale,
) -> Vec<ScoringCard> {
    scoring_queue(study_cards, lang)
        .into_iter()
        .filter_map(|card_id| study_cards.get(&card_id))
        .map(|sc| extract_card_data(sc, lang, locale))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use origa::domain::JapaneseLevel;

    #[test]
    fn build_scoring_cards_follows_the_domain_queue() {
        // The projection keeps the domain order (words by question text)
        // and reads each card by the id the queue returned. Section order
        // (grammar → kanji → words → phrases) is pinned in origa.
        let question = |text: &str| {
            let card: origa::domain::Card = serde_json::from_str(&format!(
                r#"{{"Vocabulary":{{"word":{{"text":"{text}"}},"reverse_side":null,"pos":null}}}}"#
            ))
            .expect("vocab card");
            card
        };
        let mut study_cards = std::collections::HashMap::new();
        for card in [question("ん"), question("あ"), question("か")] {
            let sc = StudyCard::new(card);
            study_cards.insert(*sc.card_id(), sc);
        }
        let cards = build_scoring_cards(&study_cards, &NativeLanguage::English, Locale::en);
        let questions: Vec<&str> = cards.iter().map(|c| c.question.as_str()).collect();
        assert_eq!(questions, vec!["あ", "か", "ん"]);
        assert!(cards.iter().all(|c| c.card_type == CardType::Vocabulary));
        for card in &cards {
            assert!(study_cards.contains_key(&card.card_id));
        }
    }

    #[test]
    fn build_scoring_cards_keeps_sections_and_skips_known_cards() {
        // The queue of the onboarding scoring step through the UI projection:
        // sections follow the domain order, a rated card never enters.
        origa::dictionary::counters::init_minimal_counters();
        let counter = StudyCard::new(DomainCard::Counter(origa::domain::CounterCard::new("本")));
        let phrase = StudyCard::new(DomainCard::Phrase(origa::domain::PhraseCard::new(
            Ulid::new(),
        )));
        let phrase_card_id = *phrase.card_id();
        let mut user = origa::domain::User::new(
            "tester@origa.local".to_string(),
            NativeLanguage::English,
            None,
        );
        let known_vocab = user
            .create_card(
                serde_json::from_str::<DomainCard>(
                    r#"{"Vocabulary":{"word":{"text":"あ"},"reverse_side":null,"pos":null}}"#,
                )
                .expect("vocab card"),
            )
            .expect("card created")
            .clone();
        user.rate_card(
            *known_vocab.card_id(),
            origa::domain::Rating::Good,
            origa::domain::RateMode::StandardLesson,
            origa::domain::RatingContext::Explicit,
        )
        .expect("card rated");
        let known = user
            .knowledge_set()
            .get_card(*known_vocab.card_id())
            .expect("rated card");
        assert!(!known.memory().is_new(), "fixture must be rated");
        let mut study_cards = std::collections::HashMap::new();
        for study_card in [phrase, counter, known.clone()] {
            study_cards.insert(*study_card.card_id(), study_card);
        }

        let cards = build_scoring_cards(&study_cards, &NativeLanguage::English, Locale::en);

        // Inserted phrase first: the counter section still comes after it.
        let types: Vec<CardType> = cards.iter().map(|c| c.card_type).collect();
        assert_eq!(types, vec![CardType::Phrase, CardType::Counter]);
        assert_eq!(cards[0].card_id, phrase_card_id);
        assert!(
            cards.iter().all(|c| c.card_id != *known.card_id()),
            "a rated card stays out of the scoring queue"
        );
    }

    #[test]
    fn japanese_level_ordering_n5_lowest() {
        // Sanity-check the JapaneseLevel ordering assumed by import code paths
        // that derive target_level — keeps the test module self-documenting.
        assert!(JapaneseLevel::N5 < JapaneseLevel::N4);
        assert!(JapaneseLevel::N4 < JapaneseLevel::N3);
        assert!(JapaneseLevel::N3 < JapaneseLevel::N2);
        assert!(JapaneseLevel::N2 < JapaneseLevel::N1);
    }
}
