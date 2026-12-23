//! Горизонт новых карт (uwuwu#2995): когда пользователь снова получит
//! новые карты. Новые карты приходят только через руку знакомства, а
//! рука откладывается при глубокой очереди долга. Здесь живёт само
//! правило долга — им пользуется и отбор руки, и Главная.

use super::{Card, KnowledgeSet, StudyCard};
use crate::domain::{HAND_MAX_SIZE, MAX_LESSON_SIZE};

/// Когда откроется следующая рука знакомства с новыми картами.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewCardsHorizon {
    /// Долг короткий: рука идёт в следующем уроке.
    NextLesson,
    /// Оценка числа уроков до руки: один урок закрывает не больше
    /// [`MAX_LESSON_SIZE`] карт долга.
    InLessons(usize),
    /// Дневной лимит новых карт исчерпан.
    DailyLimit,
    /// Новых карт в колоде нет.
    DeckExhausted,
}

/// Долг перед знакомством: просроченное ревью карты, занимающей слот
/// урока. Новые карты долгом не считаются (они и есть кандидаты руки),
/// фразы живут собственными пайплайнами, счётчики идут пачками связок и
/// семантически не ревьюятся, а примеры и «Уже знаю» (стабильность выше
/// порога) осознанно просрочены и нагрузкой обучения не являются.
pub fn is_due_debt(study_card: &StudyCard) -> bool {
    // Пример слова в тело урока не входят (отбор `lesson_builder` их
    // исключает) и слот не занимают, но с шагом Learning в минуты
    // быстро снова становятся due — как долг они закрывали руку после
    // каждого урока с примерами (uwuwu#3014).
    !matches!(
        study_card.card(),
        Card::Phrase(_) | Card::Counter(_) | Card::Example(_)
    ) && !study_card.memory().is_new()
        && !study_card.memory().is_known_card()
        && study_card.memory().is_due()
}

pub fn due_debt_count(knowledge_set: &KnowledgeSet) -> usize {
    knowledge_set
        .study_cards()
        .values()
        .filter(|study_card| is_due_debt(study_card))
        .count()
}

/// Влезает ли полная рука поверх due-хвоста в один урок. Короткий хвост
/// руку не откладывает; глубокая очередь откладывает до очистки долга.
pub fn hand_fits_due_queue(due_debts: usize) -> bool {
    due_debts.saturating_add(HAND_MAX_SIZE) <= MAX_LESSON_SIZE
}

/// Число уроков до руки по величине долга: минимум один.
pub fn lessons_until_hand(due_debts: usize) -> usize {
    let free = MAX_LESSON_SIZE.saturating_sub(HAND_MAX_SIZE);
    (due_debts.saturating_sub(free)).div_ceil(MAX_LESSON_SIZE)
}

/// Горизонт новых карт по состоянию набора и остатку дневного лимита.
/// Порядок причин тот же, что в отборе руки: лимит, пустая колода, долг.
pub fn new_cards_horizon(
    knowledge_set: &KnowledgeSet,
    daily_new_remaining: usize,
) -> NewCardsHorizon {
    if daily_new_remaining == 0 {
        return NewCardsHorizon::DailyLimit;
    }
    let has_new_cards = knowledge_set.study_cards().values().any(|study_card| {
        study_card.memory().is_new() && !matches!(study_card.card(), Card::Phrase(_))
    });
    if !has_new_cards {
        return NewCardsHorizon::DeckExhausted;
    }
    let due_debts = due_debt_count(knowledge_set);
    if hand_fits_due_queue(due_debts) {
        NewCardsHorizon::NextLesson
    } else {
        NewCardsHorizon::InLessons(lessons_until_hand(due_debts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        CounterCard, Difficulty, ExampleCard, MemoryState, PhraseCard, Question, Rating, Stability,
        VocabularyCard,
    };
    use chrono::{Duration, Utc};

    fn card_in_progress(word: &str, next_review: chrono::DateTime<Utc>) -> StudyCard {
        let mut study_card = StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).unwrap(),
        )));
        let memory = MemoryState::new(
            Stability::new(10.0).unwrap(),
            Difficulty::new(5.0).unwrap(),
            next_review,
        );
        study_card.apply_review(memory, Rating::Good);
        study_card
    }

    fn set_with(cards: Vec<StudyCard>) -> KnowledgeSet {
        let mut set = KnowledgeSet::new();
        for card in cards {
            let card_id = *card.card_id();
            set.study_cards_mut_for_test().insert(card_id, card);
        }
        set
    }

    fn set_with_debt(debts: usize, new_cards: usize) -> KnowledgeSet {
        let mut cards: Vec<StudyCard> = (0..debts)
            .map(|i| card_in_progress(&format!("долг{i}"), Utc::now() - Duration::hours(1)))
            .collect();
        for i in 0..new_cards {
            cards.push(StudyCard::new(Card::Vocabulary(VocabularyCard::new(
                Question::new(format!("новая{i}")).unwrap(),
            ))));
        }
        set_with(cards)
    }

    #[test]
    fn overdue_in_progress_card_is_debt() {
        assert!(is_due_debt(&card_in_progress(
            "猫",
            Utc::now() - Duration::hours(1)
        )));
    }

    #[test]
    fn future_new_and_counter_cards_are_not_debt() {
        assert!(!is_due_debt(&card_in_progress(
            "犬",
            Utc::now() + Duration::days(1)
        )));
        let new = StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new("魚".to_string()).unwrap(),
        )));
        assert!(!is_due_debt(&new));
        assert!(!is_due_debt(&StudyCard::new(Card::Counter(
            CounterCard::new("本")
        ))));
        assert!(!is_due_debt(&StudyCard::new(Card::Phrase(
            PhraseCard::new(ulid::Ulid::new())
        ))));
    }

    /// «Уже знаю»: стабильность выше порога известности — карта
    /// осознанно просрочена, знакомство из-за неё не откладывается.
    #[test]
    fn overdue_known_card_is_not_debt() {
        let mut known = card_in_progress("単語", Utc::now() - Duration::hours(1));
        let memory = MemoryState::new(
            Stability::new(22.0).unwrap(),
            Difficulty::new(3.0).unwrap(),
            Utc::now() - Duration::hours(1),
        );
        known.apply_review(memory, Rating::Easy);
        assert!(!is_due_debt(&known));
    }

    /// Пример не занимает слот урока — долгом не является (uwuwu#3014).
    #[test]
    fn overdue_example_is_not_debt() {
        let mut example = StudyCard::new(Card::Example(ExampleCard::new("テスト", 1)));
        let memory = MemoryState::new(
            Stability::new(10.0).unwrap(),
            Difficulty::new(5.0).unwrap(),
            Utc::now() - Duration::minutes(10),
        );
        example.apply_review(memory, Rating::Good);
        assert!(!is_due_debt(&example));
    }

    #[test]
    fn lessons_follow_the_debt_depth() {
        let free = MAX_LESSON_SIZE - HAND_MAX_SIZE;
        assert_eq!(lessons_until_hand(0), 0);
        assert_eq!(lessons_until_hand(free), 0);
        assert_eq!(lessons_until_hand(free + 1), 1);
        assert_eq!(lessons_until_hand(free + MAX_LESSON_SIZE), 1);
        assert_eq!(lessons_until_hand(free + MAX_LESSON_SIZE + 1), 2);
    }

    #[test]
    fn short_debt_puts_new_cards_in_the_next_lesson() {
        let free = MAX_LESSON_SIZE - HAND_MAX_SIZE;
        let set = set_with_debt(free, 3);
        assert_eq!(new_cards_horizon(&set, 10), NewCardsHorizon::NextLesson);
    }

    #[test]
    fn deep_debt_estimates_lessons() {
        let free = MAX_LESSON_SIZE - HAND_MAX_SIZE;
        let set = set_with_debt(free + MAX_LESSON_SIZE + 1, 3);
        assert_eq!(new_cards_horizon(&set, 10), NewCardsHorizon::InLessons(2));
    }

    #[test]
    fn spent_daily_limit_and_empty_deck_come_before_debt() {
        let free = MAX_LESSON_SIZE - HAND_MAX_SIZE;
        let deep = set_with_debt(free + 1, 3);
        assert_eq!(new_cards_horizon(&deep, 0), NewCardsHorizon::DailyLimit);
        let no_new = set_with_debt(free + 1, 0);
        assert_eq!(
            new_cards_horizon(&no_new, 10),
            NewCardsHorizon::DeckExhausted
        );
    }

    /// Согласованность с отбором руки: рука открывается тогда и только
    /// тогда, когда горизонт — «следующий урок».
    #[test]
    fn horizon_next_lesson_matches_the_hand_gate() {
        for debts in [0, 3, MAX_LESSON_SIZE - HAND_MAX_SIZE] {
            assert!(hand_fits_due_queue(debts), "debt {debts} fits");
        }
        for debts in [MAX_LESSON_SIZE - HAND_MAX_SIZE + 1, 40] {
            assert!(!hand_fits_due_queue(debts), "debt {debts} defers the hand");
        }
    }
}
