use std::collections::HashMap;

use ulid::Ulid;

use crate::domain::NativeLanguage;
use crate::domain::knowledge::{Card, CardType, StudyCard};

/// Очередь скоринга онбординга (uwuwu#3102, пункт 7 аудита): только новые
/// карты, сгруппированные по секции типа (`CardType::scoring_section`), внутри
/// секции — по тексту вопроса, при равном вопросе — по `Ulid`, чтобы порядок
/// не зависел от `HashMap`.
pub fn scoring_queue(study_cards: &HashMap<Ulid, StudyCard>, lang: &NativeLanguage) -> Vec<Ulid> {
    let mut queue: Vec<(u8, String, Ulid)> = study_cards
        .values()
        .filter(|study_card| study_card.memory().is_new())
        .map(|study_card| {
            (
                CardType::from(study_card.card()).scoring_section(),
                question_text(study_card.card(), lang),
                *study_card.card_id(),
            )
        })
        .collect();
    queue.sort();
    queue.into_iter().map(|(_, _, id)| id).collect()
}

/// Текст вопроса так же, как его показывает шаг скоринга: слово, знак кандзи,
/// образец грамматики (пустая строка, если образец недоступен), вопрос фразы,
/// суффикс счёта, слово примера.
fn question_text(card: &Card, lang: &NativeLanguage) -> String {
    match card {
        Card::Vocabulary(v) => v.word().text().to_string(),
        Card::Kanji(k) => k.kanji().text().to_string(),
        Card::Grammar(g) => g
            .pattern(lang)
            .map(|q| q.text().to_string())
            .unwrap_or_default(),
        Card::Phrase(p) => p.question().unwrap_or_default(),
        Card::Counter(c) => c.suffix().to_string(),
        Card::Example(e) => e.word().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::domain::knowledge::{
        CounterCard, GrammarRuleCard, KanjiCard, PhraseCard, VocabularyCard,
    };
    use crate::domain::value_objects::Question;

    fn new_card(card: Card) -> (Ulid, StudyCard) {
        let study_card = StudyCard::new(card);
        (*study_card.card_id(), study_card)
    }

    fn queue_of(cards: Vec<Card>) -> Vec<Card> {
        let lang = NativeLanguage::English;
        let study_cards: HashMap<Ulid, StudyCard> = cards.into_iter().map(new_card).collect();
        let by_id: HashMap<Ulid, Card> = study_cards
            .iter()
            .map(|(id, sc)| (*id, sc.card().clone()))
            .collect();
        scoring_queue(&study_cards, &lang)
            .into_iter()
            .map(|id| by_id[&id].clone())
            .collect()
    }

    fn word(text: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(text.to_string()).unwrap(),
        ))
    }

    #[test]
    fn sections_are_dense_and_ordered() {
        assert_eq!(CardType::Grammar.scoring_section(), 0);
        assert_eq!(CardType::Kanji.scoring_section(), 1);
        assert_eq!(CardType::Vocabulary.scoring_section(), 2);
        assert_eq!(CardType::Phrase.scoring_section(), 3);
        assert_eq!(CardType::Counter.scoring_section(), 4);
        assert_eq!(CardType::Example.scoring_section(), 5);
    }

    #[test]
    fn queue_groups_by_section_then_question() {
        crate::dictionary::counters::init_minimal_counters();
        let queue = queue_of(vec![
            word("いう"),
            Card::Phrase(PhraseCard::new_test_with_id(Ulid::new())),
            word("ああ"),
            Card::Grammar(GrammarRuleCard::new_test()),
            Card::Kanji(KanjiCard::new_test("本".to_string())),
            Card::Counter(CounterCard::new("本")),
        ]);

        assert!(matches!(queue[0], Card::Grammar(_)));
        assert!(matches!(queue[1], Card::Kanji(_)));
        assert!(matches!(queue[2], Card::Vocabulary(_)));
        assert!(matches!(queue[3], Card::Vocabulary(_)));
        assert!(matches!(queue[4], Card::Phrase(_)));
        assert!(matches!(queue[5], Card::Counter(_)));
    }

    #[test]
    fn queue_sorts_words_by_question_text() {
        let queue = queue_of(vec![word("ん"), word("あ"), word("か")]);
        let texts: Vec<String> = queue
            .iter()
            .map(|c| match c {
                Card::Vocabulary(v) => v.word().text().to_string(),
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(texts, vec!["あ", "か", "ん"]);
    }

    #[test]
    fn queue_is_stable_for_equal_questions() {
        let lang = NativeLanguage::English;
        // Two new cards with one question: the key order of the map is
        // varied, the queue is not.
        let low_card = StudyCard::new(word("あ"));
        let high_card = StudyCard::new(word("あ"));
        let (low, high) = (*low_card.card_id(), *high_card.card_id());
        let mut forward = HashMap::new();
        forward.insert(low, low_card.clone());
        forward.insert(high, high_card.clone());
        let mut backward = HashMap::new();
        backward.insert(high, high_card);
        backward.insert(low, low_card);
        let mut expected = vec![low, high];
        expected.sort();
        for cards in [&forward, &backward] {
            assert_eq!(scoring_queue(cards, &lang), expected);
        }
    }

    #[test]
    fn empty_queue_for_no_new_cards() {
        let lang = NativeLanguage::English;
        let (id, mut study_card) = new_card(word("あ"));
        let learning = crate::domain::MemoryState::new(
            crate::domain::Stability::new(1.0).unwrap(),
            crate::domain::Difficulty::new(3.0).unwrap(),
            chrono::Utc::now(),
        );
        study_card.apply_review(learning, crate::domain::Rating::Good);
        assert!(!study_card.memory().is_new(), "fixture must be non-new");
        let cards = HashMap::from([(id, study_card)]);
        assert!(scoring_queue(&cards, &lang).is_empty());
    }
}
