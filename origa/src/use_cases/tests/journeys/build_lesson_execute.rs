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
    LessonData, LessonRandomizer, NativeLanguage, NewCardPolicy, PhraseCard, StepContent, User,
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
            &StepContent::new(),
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
            &StepContent::new(),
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
            &StepContent::new(),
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
            &StepContent::new(),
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

/// Фикстурный индекс примеров под тест-локом: слово たべる с двумя
/// примерами (101 лёгкое, 102 трудное по числу незнакомых слов).
/// Сброс индекса на выходе — по образцу determinism_tests.
struct ExampleIndexReset;

impl Drop for ExampleIndexReset {
    fn drop(&mut self) {
        crate::dictionary::example::reset_example_index_for_test();
    }
}

fn install_example_fixture() -> (std::sync::MutexGuard<'static, ()>, ExampleIndexReset) {
    use crate::dictionary::example::{
        EXAMPLE_INDEX_TEST_LOCK, init_example_index, reset_example_index_for_test,
    };
    let guard = EXAMPLE_INDEX_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    reset_example_index_for_test();
    init_example_index(
        r#"{ "v": 1, "h": "", "s": 200, "words": {
            "たべる": { "refs": [[101, 0, 3], [102, 0, 3]] }
        } }"#,
    )
    .expect("fixture example index");
    (guard, ExampleIndexReset)
}

fn premiere_sentence(lesson: &LessonData) -> Option<u32> {
    lesson
        .cards
        .iter()
        .find_map(|(_, lesson_card)| match lesson_card.view() {
            crate::domain::LessonCardView::Example {
                sentence_id,
                premiere: true,
                ..
            } => Some(*sentence_id),
            _ => None,
        })
}

#[tokio::test]
#[expect(
    clippy::await_holding_lock,
    reason = "the std lock serializes tests over the process-global example index; the fixture must stay installed across the awaited execute"
)]
async fn execute_retargets_the_premiere_to_the_easiest_sentence() {
    crate::corpus::real_dictionaries_or_skip!();
    setup();
    let (_guard, _reset) = install_example_fixture();

    let (mut owner, _) = user_with_known(&["test", "hello", "thanks"]);
    let vocabulary = crate::domain::VocabularyCard::new(
        crate::domain::Question::new("たべる".to_string()).expect("question"),
    );
    let study_card = owner
        .create_card(Card::Vocabulary(vocabulary))
        .expect("vocabulary card");
    // In-progress and due, so the companion pass attaches a premiere.
    owner
        .knowledge_set_mut()
        .study_cards_mut_for_test()
        .get_mut(study_card.card_id())
        .expect("seeded card")
        .seed_first_review(crate::domain::MemoryState::new(
            crate::domain::Stability::new(3.0).unwrap(),
            crate::domain::Difficulty::new(5.0).unwrap(),
            chrono::Utc::now() - chrono::Duration::days(2),
        ));

    // Guard: on seed 4 the selection alone deals the harder sentence.
    let selected =
        SelectCardsToLessonUseCase::new(&InMemoryUserRepository::with_user(owner.clone()))
            .execute(
                NewCardPolicy::Inject,
                &StepContent::new(),
                &mut LessonRandomizer::from_seed(4),
            )
            .await
            .expect("selection");
    assert_eq!(
        premiere_sentence(&selected),
        Some(102),
        "the selection deals the harder premiere on seed 4"
    );

    let repo = InMemoryUserRepository::with_user(owner);
    let source = FakeSource {
        // 101: one unknown word (ご飯); 102: two (猫, 魚). 食べる is in the deck.
        sentences: vec![(101, "ご飯を食べる"), (102, "猫は魚を食べる")],
        known_phrases: HashSet::new(),
    };

    let built = BuildLessonUseCase::new(&repo, &source)
        .execute(
            NewCardPolicy::Inject,
            &StepContent::new(),
            &mut LessonRandomizer::from_seed(4),
            NativeLanguage::Russian,
        )
        .await
        .expect("lesson is built");

    assert_eq!(
        premiere_sentence(&built.lesson),
        Some(101),
        "execute retargets the premiere to the easiest sentence"
    );
}

#[tokio::test]
async fn execute_refreshes_phrase_views_when_details_are_cached() {
    setup();
    let (mut owner, _) = user_with_known(&["test", "hello", "thanks"]);
    for phrase_id in [phrase_id_hello(), phrase_id_thanks()] {
        let study_card = owner
            .create_card(Card::Phrase(PhraseCard::new(phrase_id)))
            .expect("phrase card");
        owner
            .mark_card_as_known(*study_card.card_id())
            .expect("phrase known");
    }
    let repo = InMemoryUserRepository::with_user(owner.clone());

    // Guard: the selection alone deals both phrases as plain Normal views.
    let selected = select(&InMemoryUserRepository::with_user(owner)).await;
    assert!(
        selected
            .cards
            .iter()
            .filter(|(_, lc)| matches!(lc.view().card(), Card::Phrase(_)))
            .all(|(_, lc)| matches!(lc.view(), crate::domain::LessonCardView::Normal(_))),
        "the selection deals plain phrase views"
    );

    let source = FakeSource {
        sentences: Vec::new(),
        known_phrases: HashSet::from([phrase_id_hello(), phrase_id_thanks()]),
    };
    let built = BuildLessonUseCase::new(&repo, &source)
        .execute(
            NewCardPolicy::Inject,
            &StepContent::new(),
            &mut LessonRandomizer::from_seed(SEED),
            NativeLanguage::Russian,
        )
        .await
        .expect("lesson is built");

    assert!(
        built.lesson.cards.iter().any(|(_, lc)| matches!(
            lc.view(),
            crate::domain::LessonCardView::PhraseListen { .. }
        )),
        "execute rebuilds at least one cached phrase view after the cleanup"
    );
}
