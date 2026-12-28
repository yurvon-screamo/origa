//! Политика ошибок оценки с созданием фраз (uwuwu#3104, UC-3104-3,
//! таблица «Срез 3» в теле задачи). Ошибка оценки не отменяет шаг фраз и
//! возвращается в конце; ошибка чтения пользователя в шаге фраз
//! логируется, наружу `Ok`. Фразы создаются на `Good` и на `Easy`.

use rstest::rstest;
use ulid::Ulid;

use super::rate_with_phrase_seeding::{
    phrase_id_hello, phrase_id_thanks, phrase_ids, setup, user_with_known,
};
use crate::domain::Card;
use crate::domain::{CardType, OrigaError, PhraseCard, RateMode, Rating};
use crate::traits::UserRepository;
use crate::use_cases::RateCardWithPhraseSeedingUseCase;
use crate::use_cases::tests::fixtures::{InMemoryUserRepository, ReadScript, ScriptedRepo};

async fn rate_good(repo: &impl UserRepository, card_id: Ulid) -> Result<(), OrigaError> {
    RateCardWithPhraseSeedingUseCase::new(repo)
        .execute(
            card_id,
            CardType::Vocabulary,
            RateMode::StandardLesson,
            Rating::Good,
            None,
        )
        .await
}

#[rstest]
#[case(Rating::Good)]
#[case(Rating::Easy)]
#[tokio::test]
async fn rating_good_or_easy_creates_ready_phrase_cards(#[case] rating: Rating) {
    setup();
    let (user, card_ids) = user_with_known(&["test", "hello", "thanks"]);
    let repo = InMemoryUserRepository::with_user(user);

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            card_ids[0],
            CardType::Vocabulary,
            RateMode::StandardLesson,
            rating,
            None,
        )
        .await
        .expect("rating with phrase seeding");

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(
        phrase_ids(&saved),
        vec![phrase_id_hello(), phrase_id_thanks()],
        "{rating:?} creates the ready phrases"
    );
}

#[tokio::test]
async fn rating_error_is_returned_after_the_phrase_step_still_ran() {
    setup();
    let (user, card_ids) = user_with_known(&["test", "hello", "thanks"]);
    // The first save belongs to the rating: it fails, the phrase step's
    // own save succeeds.
    let repo = ScriptedRepo::new(user, ReadScript::default(), 1);

    let result = rate_good(&repo, card_ids[0]).await;

    assert!(result.is_err(), "the rating error reaches the caller");
    let saved = repo.inner().get_current_user().await.unwrap().unwrap();
    assert_eq!(
        phrase_ids(&saved),
        vec![phrase_id_hello(), phrase_id_thanks()],
        "the phrase step runs after a failed rating"
    );
}

#[tokio::test]
async fn phrase_step_tolerates_a_failed_user_read() {
    setup();
    let (user, card_ids) = user_with_known(&["test", "hello"]);
    // Read 1 is the rating's; read 2 is the phrase step's.
    let repo = ScriptedRepo::new(
        user,
        ReadScript {
            fail_read: Some(2),
            none_read: None,
        },
        0,
    );

    rate_good(&repo, card_ids[0])
        .await
        .expect("a failed phrase-step read is not an error");

    assert_eq!(repo.reads(), 2, "the phrase step reached its read");
    let saved = repo.inner().get_current_user().await.unwrap().unwrap();
    assert!(phrase_ids(&saved).is_empty());
}

#[tokio::test]
async fn phrase_step_tolerates_a_missing_user() {
    setup();
    let (user, card_ids) = user_with_known(&["test", "hello"]);
    let repo = ScriptedRepo::new(
        user,
        ReadScript {
            fail_read: None,
            none_read: Some(2),
        },
        0,
    );

    rate_good(&repo, card_ids[0])
        .await
        .expect("no user in the phrase step is not an error");

    assert_eq!(repo.reads(), 2, "the phrase step reached its read");
    let saved = repo.inner().get_current_user().await.unwrap().unwrap();
    assert!(phrase_ids(&saved).is_empty());
}

#[tokio::test]
async fn vocabulary_type_declared_for_a_phrase_card_creates_no_phrases() {
    setup();
    let (mut user, _) = user_with_known(&["test", "hello"]);
    let phrase = user
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_thanks())))
        .expect("phrase card");
    let repo = ScriptedRepo::new(user, ReadScript::default(), 0);

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            *phrase.card_id(),
            CardType::Vocabulary,
            RateMode::PhraseReview,
            Rating::Good,
            None,
        )
        .await
        .expect("a wrong declared type is not an error");

    assert_eq!(repo.reads(), 2, "the declared type opens the phrase step");
    let saved = repo.inner().get_current_user().await.unwrap().unwrap();
    assert_eq!(
        phrase_ids(&saved),
        vec![phrase_id_thanks()],
        "the deck card type decides: no phrases for a phrase card"
    );
}
