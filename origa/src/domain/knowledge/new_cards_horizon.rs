//! Горизонт новых карт (uwuwu#2995): когда пользователь снова получит
//! новые карты. Новые карты приходят только через руку знакомства, а
//! рука откладывается при глубокой очереди долга. Здесь живёт само
//! правило долга — им пользуется и отбор руки, и Главная.

use super::{Card, KnowledgeSet, StudyCard};
use chrono::Utc;

use crate::domain::memory::GhostState;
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

/// Долг перед знакомством: карты, которые уроки реально берут до руки
/// новых карт. Новые карты долгом не считаются (они и есть кандидаты
/// руки), фразы живут собственными пайплайнами, счётчики идут пачками
/// связок и семантически не ревьюятся. Просроченные «Уже знаю» входят:
/// отбор урока берёт их в ядро, и они занимают слоты. Карта с активным
/// добиванием и закрытым окном в урок не попадает, пока окно не
/// откроется, поэтому уроки такой долг не закрывают (uwuwu#3135).
pub fn is_due_debt(study_card: &StudyCard) -> bool {
    let memory = study_card.memory();
    // Пример слова в тело урока не входят (отбор `lesson_builder` их
    // исключает) и слот не занимают, но с шагом Learning в минуты
    // быстро снова становятся due — как долг они закрывали руку после
    // каждого урока с примерами (uwuwu#3014).
    let ghost_window_closed = match memory.ghost() {
        Some(GhostState::Active { due_at, .. }) => due_at > &Utc::now(),
        _ => false,
    };
    !matches!(
        study_card.card(),
        Card::Phrase(_) | Card::Counter(_) | Card::Example(_)
    ) && !memory.is_new()
        && memory.is_due()
        && !ghost_window_closed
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
    use crate::domain::memory::{GhostRung, GhostState};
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

    /// Просроченная «Уже знаю» (стабильность выше порога известности)
    /// занимает слот урока через `fill_core_due_known` — долг (uwuwu#3135,
    /// R2: долгом считают карты, которые урок реально берёт до руки).
    #[test]
    fn overdue_known_card_is_debt() {
        let mut known = card_in_progress("単語", Utc::now() - Duration::hours(1));
        let memory = MemoryState::new(
            Stability::new(22.0).unwrap(),
            Difficulty::new(3.0).unwrap(),
            Utc::now() - Duration::hours(1),
        );
        known.apply_review(memory, Rating::Easy);
        assert!(!known.memory().is_new());
        assert!(is_due_debt(&known));
    }

    /// Карта с активным добиванием и закрытым окном в урок не попадает
    /// (отбор ядра исключает активные добивания, рука добиваний ждёт
    /// окна): уроки такой долг не закрывают, рукой он не считается
    /// (uwuwu#3135, R2).
    #[test]
    fn ghost_with_closed_window_is_not_debt() {
        let now = Utc::now();
        let mut closed = card_in_progress("閉", now - Duration::hours(1));
        closed
            .memory_history_mut_for_test()
            .set_ghost_for_test(Some(GhostState::active(
                GhostRung::Second,
                now + Duration::days(1),
                now - Duration::hours(2),
            )));
        assert!(closed.memory().is_due());
        assert!(!is_due_debt(&closed));

        let free = MAX_LESSON_SIZE - HAND_MAX_SIZE;
        let mut cards: Vec<StudyCard> = (0..=free)
            .map(|i| card_in_progress(&format!("добивание{i}"), now - Duration::hours(1)))
            .collect();
        for card in &mut cards {
            card.memory_history_mut_for_test()
                .set_ghost_for_test(Some(GhostState::active(
                    GhostRung::First,
                    now + Duration::hours(3),
                    now - Duration::hours(1),
                )));
        }
        cards.push(StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new("новая".to_string()).unwrap(),
        ))));
        assert_eq!(
            new_cards_horizon(&set_with(cards), 10),
            NewCardsHorizon::NextLesson
        );
    }

    /// Активное добивание с открытым окном идёт в урок рукой добиваний:
    /// слот занимает, поэтому остаётся долгом.
    #[test]
    fn ghost_with_open_window_is_debt() {
        let now = Utc::now();
        let mut open = card_in_progress("開", now - Duration::hours(1));
        open.memory_history_mut_for_test()
            .set_ghost_for_test(Some(GhostState::active(
                GhostRung::First,
                now - Duration::hours(1),
                now - Duration::hours(2),
            )));
        assert!(is_due_debt(&open));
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
