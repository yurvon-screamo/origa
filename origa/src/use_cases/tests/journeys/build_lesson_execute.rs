//! Сборка урока через `BuildLessonUseCase::execute` (uwuwu#3104,
//! UC-3104-4, таблица «Срез 4» в теле задачи): отбор карт, затем чистка
//! пропавших фраз. Ошибка отбора возвращается наружу; ошибка сохранения
//! после чистки логируется, урок публикуется без удалённой фразы.

use std::collections::HashSet;

use ulid::Ulid;

use super::build_lesson::{FakeSource, setup};
use super::rate_with_phrase_seeding::{phrase_id_hello, phrase_id_thanks, user_with_known};
use crate::domain::Card;
use crate::domain::{
    JlptContent, LessonData, LessonRandomizer, NativeLanguage, NewCardPolicy, PhraseCard, User,
};
use crate::traits::UserRepository;
use crate::use_cases::BuildLessonUseCase;
use crate::use_cases::SelectCardsToLessonUseCase;
use crate::use_cases::tests::fixtures::{InMemoryUserRepository, ReadScript, ScriptedRepo};

const SEED: u64 = 7;

/// Колода: три известных слова и две фразы из фикстурного индекса, обе
/// попадают в урок как хвостовые. Детали фразы `hello` источник не
/// отдаёт (чанк загружен, фразы в нём нет — пропала навсегда), детали
/// `thanks` загружены.
fn deck_with_phrases() -> User {
    let (mut owner, _) = user_with_known(&["test", "hello", "thanks"]);
    owner
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_hello())))
        .expect("phrase card");
    owner
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_thanks())))
        .expect("phrase card");
    owner
}

fn source() -> FakeSource {
    FakeSource {
        sentences: Vec::new(),
        known_phrases: HashSet::from([phrase_id_thanks()]),
    }
}

fn phrase_ids_in(lesson: &LessonData) -> Vec<Ulid> {
    lesson
        .cards
        .iter()
        .filter_map(|(_, lesson_card)| match lesson_card.view().card() {
            Card::Phrase(phrase_card) => Some(*phrase_card.phrase_id()),
            _ => None,
        })
        .collect()
}

fn deck_phrase_ids(user: &User) -> Vec<Ulid> {
    user.knowledge_set()
        .study_cards()
        .values()
        .filter_map(|study_card| match study_card.card() {
            Card::Phrase(phrase_card) => Some(*phrase_card.phrase_id()),
            _ => None,
        })
        .collect()
}

async fn select(repo: &InMemoryUserRepository) -> LessonData {
    SelectCardsToLessonUseCase::new(repo)
        .execute(
            NewCardPolicy::Inject,
            &JlptContent::new(),
            &mut LessonRandomizer::from_seed(SEED),
        )
        .await
        .expect("selection")
}

#[tokio::test]
async fn execute_drops_a_permanently_missing_phrase_and_keeps_a_loaded_one() {
    setup();
    let owner = deck_with_phrases();
    // The guard: the selection alone deals both phrases, so the cleanup
    // is the step that removes the missing one.
    let selected = select(&InMemoryUserRepository::with_user(owner.clone())).await;
    let mut dealt = phrase_ids_in(&selected);
    dealt.sort();
    assert_eq!(
        dealt,
        vec![phrase_id_hello(), phrase_id_thanks()],
        "the selection deals both phrases before the cleanup"
    );
    let repo = InMemoryUserRepository::with_user(owner);

    let built = BuildLessonUseCase::new(&repo, &source())
        .execute(
            NewCardPolicy::Inject,
            &JlptContent::new(),
            &mut LessonRandomizer::from_seed(SEED),
            NativeLanguage::Russian,
        )
        .await
        .expect("lesson is built");

    assert_eq!(
        phrase_ids_in(&built.lesson),
        vec![phrase_id_thanks()],
        "the missing phrase left the lesson, the loaded one stays"
    );
    let mut deck = deck_phrase_ids(&repo.get_current_user().await.unwrap().unwrap());
    deck.sort();
    assert_eq!(
        deck,
        vec![phrase_id_thanks()],
        "the missing phrase left the deck, the loaded one stays"
    );
}

#[tokio::test]
async fn execute_publishes_the_lesson_when_the_cleanup_save_fails() {
    setup();
    let repo = ScriptedRepo::new(deck_with_phrases(), ReadScript::default(), usize::MAX);

    let built = BuildLessonUseCase::new(&repo, &source())
        .execute(
            NewCardPolicy::Inject,
            &JlptContent::new(),
            &mut LessonRandomizer::from_seed(SEED),
            NativeLanguage::Russian,
        )
        .await
        .expect("a failed cleanup save is not an error");

    assert_eq!(
        phrase_ids_in(&built.lesson),
        vec![phrase_id_thanks()],
        "the lesson is published without the missing phrase"
    );
    let mut deck = deck_phrase_ids(&repo.inner().get_current_user().await.unwrap().unwrap());
    deck.sort();
    assert_eq!(
        deck,
        vec![phrase_id_hello(), phrase_id_thanks()],
        "the deck keeps both phrases: the cleanup save failed"
    );
}

#[tokio::test]
async fn execute_returns_the_selection_error() {
    setup();
    let repo = ScriptedRepo::new(
        deck_with_phrases(),
        ReadScript {
            fail_read: Some(1),
            none_read: None,
        },
        0,
    );

    let result = BuildLessonUseCase::new(&repo, &source())
        .execute(
            NewCardPolicy::Inject,
            &JlptContent::new(),
            &mut LessonRandomizer::from_seed(SEED),
            NativeLanguage::Russian,
        )
        .await;

    assert!(result.is_err(), "the selection error reaches the caller");
    assert_eq!(
        repo.reads(),
        1,
        "no later step runs after a failed selection"
    );
}
