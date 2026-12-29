//! Граница срока у первого ревью после руки знакомства (uwuwu#3349).
//!
//! Приоритет первого ревью получает только карта с сидом, срок которой
//! наступил. Закрытая рука ждёт 04:00 следующего учебного дня
//! (`local_day::first_review_due`): до этого срока её карты не входят
//! в урок, каким бы пустым ни было ядро.

use crate::domain::{
    DailyBudget, JapaneseLevel, JlptContent, LessonRandomizer, NativeLanguage, NewCardPolicy, User,
};
use crate::traits::UserRepository;
use crate::use_cases::CompleteAcquaintanceHandUseCase;
use crate::use_cases::tests::fixtures::{InMemoryUserRepository, create_test_vocab_card};
use chrono::{Duration, Utc};
use ulid::Ulid;

fn lesson_card_ids(user: &User) -> Vec<Ulid> {
    user.knowledge_set()
        .cards_to_lesson_with_policy(
            DailyBudget::with_daily_cards(22),
            &JlptContent::new(),
            JapaneseLevel::N5,
            NativeLanguage::Russian,
            NewCardPolicy::Exclude,
            &mut LessonRandomizer::from_seed(42),
        )
        .cards
        .iter()
        .map(|(_, card)| card.card_id())
        .collect()
}

#[tokio::test]
async fn just_closed_hand_stays_out_of_the_lesson_until_four_am() {
    // Arrange: три новых слова, рука закрывается сейчас — юзкейс сидирует
    // первое ревью реальной формулой (04:00 следующего учебного дня)
    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let mut hand = Vec::new();
    for index in 0..3 {
        let card = user
            .create_card(create_test_vocab_card(&format!("テスト{index}")))
            .unwrap();
        hand.push(*card.card_id());
    }
    let repo = InMemoryUserRepository::with_user(user);
    CompleteAcquaintanceHandUseCase::new(&repo)
        .execute(hand.clone())
        .await
        .unwrap();
    let user = repo.get_current_user().await.unwrap().unwrap();

    // Assert: сид поставлен и ещё не наступил, в урок карты не входят
    for card_id in &hand {
        let memory = user.knowledge_set().get_card(*card_id).unwrap().memory();
        assert!(!memory.is_new());
        assert!(memory.is_first_review_pending());
        assert!(!memory.is_due(), "the real seed always lies in the future");
    }
    assert!(
        lesson_card_ids(&user).is_empty(),
        "a hand closed tonight enters no lesson before its first review is due"
    );
}

#[tokio::test]
async fn hand_from_yesterday_enters_the_lesson() {
    // Arrange: тот же путь, срок сида уже прошёл
    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let mut hand = Vec::new();
    for index in 0..3 {
        let sc = user
            .create_card(create_test_vocab_card(&format!("テスト{index}")))
            .unwrap();
        user.complete_acquaintance_hand(&[*sc.card_id()], Utc::now() - Duration::hours(1))
            .unwrap();
        hand.push(*sc.card_id());
    }

    // Act / Assert
    let ids = lesson_card_ids(&user);
    for card_id in &hand {
        assert!(
            ids.contains(card_id),
            "a due first review seed enters the lesson"
        );
    }
}

#[tokio::test]
async fn only_the_due_part_of_the_hand_takes_the_priority() {
    // Arrange: две карты с сидом, срок наступил у одной
    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let seed_at = |user: &mut User, word: &str, due: chrono::DateTime<Utc>| {
        let sc = user.create_card(create_test_vocab_card(word)).unwrap();
        user.complete_acquaintance_hand(&[*sc.card_id()], due)
            .unwrap();
        *sc.card_id()
    };
    let not_due = seed_at(&mut user, "テスト0", Utc::now() + Duration::days(1));
    let due = seed_at(&mut user, "テスト1", Utc::now() - Duration::hours(1));

    // Act
    let ids = lesson_card_ids(&user);

    // Assert
    assert!(ids.contains(&due));
    assert!(!ids.contains(&not_due));
}
