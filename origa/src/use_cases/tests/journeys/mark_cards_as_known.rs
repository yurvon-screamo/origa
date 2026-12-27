use ulid::Ulid;

use crate::domain::{
    DailyLoad, JapaneseLevel, JlptContent, NativeLanguage, OrigaError, RateMode, Rating,
    RatingContext, User,
};
use crate::traits::UserRepository;
use crate::use_cases::tests::fixtures::{InMemoryUserRepository, create_test_vocab_card};
use crate::use_cases::{MarkCardsAsKnownUseCase, SaveOnboardingLoadUseCase, SkipOnboardingUseCase};

fn jlpt_with(word: &str) -> JlptContent {
    let mut content = JlptContent::new();
    content
        .words_by_level
        .insert(JapaneseLevel::N5, [word.to_string()].into_iter().collect());
    content
}

/// Three new cards, one rated earlier (not new).
fn user_with_four_cards() -> (User, [Ulid; 4]) {
    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let mut ids = [Ulid::nil(); 4];
    for (slot, word) in ids.iter_mut().zip(["猫", "犬", "鳥", "魚"]) {
        let card = user.create_card(create_test_vocab_card(word)).unwrap();
        *slot = *card.card_id();
    }
    user.rate_card(
        ids[3],
        Rating::Good,
        RateMode::StandardLesson,
        RatingContext::Explicit,
    )
    .unwrap();
    (user, ids)
}

#[tokio::test]
async fn batch_marks_new_cards_and_skips_non_new() {
    let (user, ids) = user_with_four_cards();
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = MarkCardsAsKnownUseCase::new(&repo);

    let marked = use_case.execute(&ids, None).await.unwrap();

    assert_eq!(marked, 3);
    let saved = repo.get_current_user().await.unwrap().unwrap();
    for id in ids.iter().take(3) {
        assert!(
            saved
                .knowledge_set()
                .get_card(*id)
                .unwrap()
                .memory()
                .is_known_card()
        );
    }
    let rated = saved.knowledge_set().get_card(ids[3]).unwrap().memory();
    assert!(!rated.is_known_card(), "a non-new card stays untouched");
    assert!(!rated.is_new());
}

#[tokio::test]
async fn batch_recalculates_jlpt_progress_before_save() {
    let (user, ids) = user_with_four_cards();
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = MarkCardsAsKnownUseCase::new(&repo);
    let content = jlpt_with("猫");

    use_case.execute(&ids[..1], Some(&content)).await.unwrap();

    let saved = repo.get_current_user().await.unwrap().unwrap();
    let detail = saved
        .jlpt_progress()
        .level_progress(JapaneseLevel::N5)
        .expect("N5 progress");
    assert_eq!(
        detail.words.learned, 1,
        "the known word is counted after the batch"
    );
}

#[tokio::test]
async fn batch_without_jlpt_content_leaves_progress_alone() {
    let (user, ids) = user_with_four_cards();
    let repo = InMemoryUserRepository::with_user(user);
    let use_case = MarkCardsAsKnownUseCase::new(&repo);

    use_case.execute(&ids, None).await.unwrap();

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(
        saved
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap()
            .words
            .learned,
        0
    );
}

#[tokio::test]
async fn batch_without_current_user_is_an_error() {
    let repo = InMemoryUserRepository::new();
    let marked = MarkCardsAsKnownUseCase::new(&repo)
        .execute(&[Ulid::new()], None)
        .await;
    assert!(marked.is_err());
}

#[tokio::test]
async fn skip_onboarding_saves_load_and_marker_in_one_save() {
    let repo = InMemoryUserRepository::with_user(User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    ));
    let use_case = SkipOnboardingUseCase::new(&repo);

    use_case.execute(DailyLoad::Medium, None).await.unwrap();

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(saved.daily_load(), &DailyLoad::Medium);
    assert!(saved.is_set_imported(crate::domain::ONBOARDING_SKIPPED_KEY));
}

#[tokio::test]
async fn save_onboarding_load_recalculates_progress_with_content() {
    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = user.create_card(create_test_vocab_card("猫")).unwrap();
    let card_id = *card.card_id();
    user.mark_card_as_known(card_id).unwrap();
    let repo = InMemoryUserRepository::with_user(user);
    let content = jlpt_with("猫");
    let use_case = SaveOnboardingLoadUseCase::new(&repo);

    use_case
        .execute(DailyLoad::Heavy, Some(&content))
        .await
        .unwrap();

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(saved.daily_load(), &DailyLoad::Heavy);
    let detail = saved
        .jlpt_progress()
        .level_progress(JapaneseLevel::N5)
        .unwrap();
    assert_eq!(detail.words.learned, 1);
    assert!(!saved.is_set_imported(crate::domain::ONBOARDING_SKIPPED_KEY));
}

#[tokio::test]
async fn onboarding_load_read_failure_is_reported_as_load_not_save() {
    // Arrange: a repository whose read fails and whose save must never run.
    #[derive(Clone, Default)]
    struct UnreadableRepo {
        saves: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }
    impl crate::traits::UserRepository for UnreadableRepo {
        async fn get_current_user(&self) -> Result<Option<User>, OrigaError> {
            Err(OrigaError::RepositoryError {
                reason: "IndexedDB unavailable".to_string(),
            })
        }
        async fn save(&self, _user: &User) -> Result<(), OrigaError> {
            self.saves.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
        async fn save_sync(&self, user: &User) -> Result<(), OrigaError> {
            self.save(user).await
        }
        async fn delete(&self, _user_id: Ulid) -> Result<(), OrigaError> {
            Ok(())
        }
    }
    let repo = UnreadableRepo::default();
    let saves = repo.saves.clone();

    // Act
    let result = SaveOnboardingLoadUseCase::new(&repo)
        .execute(DailyLoad::Light, None)
        .await;
    let skipped = SkipOnboardingUseCase::new(&repo)
        .execute(DailyLoad::Light, None)
        .await;

    // Assert: the read failure is distinguishable from a save failure.
    assert!(matches!(result, Err(OrigaError::CurrentUserLoad { .. })));
    assert!(matches!(skipped, Err(OrigaError::CurrentUserLoad { .. })));
    assert_eq!(saves.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[tokio::test]
async fn save_onboarding_load_without_content_keeps_progress() {
    let repo = InMemoryUserRepository::with_user(User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    ));
    SaveOnboardingLoadUseCase::new(&repo)
        .execute(DailyLoad::Minimal, None)
        .await
        .unwrap();

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(saved.daily_load(), &DailyLoad::Minimal);
    assert_eq!(
        saved
            .jlpt_progress()
            .level_progress(JapaneseLevel::N5)
            .unwrap()
            .words
            .learned,
        0
    );
}
