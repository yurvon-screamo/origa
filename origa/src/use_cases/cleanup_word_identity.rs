//! Idempotent cleanup of historical word duplicates (uwuwu#1759).
//!
//! Runs at startup after onboarding. Deliberately uses the local `save`
//! path, like the other startup migrations: the push to the server happens
//! at the gated sync checkpoint. The user record is re-read before the
//! mutation so a writer that saved after this use case read the gate does
//! not overwrite an onboarding change. This does NOT protect against a
//! writer that read earlier and saves later: all startup writers of the
//! user record are therefore awaited in sequence by the UI caller.

use crate::domain::{OrigaError, WordIdentityCleanupReport};
use crate::traits::UserRepository;

#[derive(Clone)]
pub struct CleanupWordIdentityUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> CleanupWordIdentityUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(&self) -> Result<WordIdentityCleanupReport, OrigaError> {
        let Some(user) = self.repository.get_current_user().await? else {
            return Ok(WordIdentityCleanupReport::default());
        };
        if !user.is_onboarding_completed() {
            return Ok(WordIdentityCleanupReport::default());
        }
        // Re-read before the mutation; the first record is only a gate
        // check, never the payload we save.
        let Some(mut current) = self.repository.get_current_user().await? else {
            return Ok(WordIdentityCleanupReport::default());
        };
        if !current.is_onboarding_completed() {
            return Ok(WordIdentityCleanupReport::default());
        }
        let report = current.cleanup_word_identity();
        if report.groups_merged == 0 && report.examples_rebased == 0 && report.cards_rewritten == 0
        {
            return Ok(report);
        }
        self.repository.save(&current).await?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::future::Future;
    use ulid::Ulid;

    use crate::domain::{
        Card, ExampleCard, NativeLanguage, StudyCard, User, VocabularyCard, value_objects::Question,
    };
    use crate::use_cases::tests::fixtures::InMemoryUserRepository;

    struct CountingRepository {
        inner: InMemoryUserRepository,
        saves: Cell<usize>,
    }

    impl UserRepository for CountingRepository {
        fn get_current_user(&self) -> impl Future<Output = Result<Option<User>, OrigaError>> {
            self.inner.get_current_user()
        }

        fn save(&self, user: &User) -> impl Future<Output = Result<(), OrigaError>> {
            self.saves.set(self.saves.get() + 1);
            self.inner.save(user)
        }

        fn delete(&self, user_id: Ulid) -> impl Future<Output = Result<(), OrigaError>> {
            self.inner.delete(user_id)
        }
    }

    fn user_with_alias_pair() -> User {
        let mut user = User::new("m@e.st".to_string(), NativeLanguage::Russian, None);
        user.mark_onboarding_completed();
        for word in ["祭", "祭り"] {
            let card = Card::Vocabulary(VocabularyCard::new(
                Question::new(word.to_string()).unwrap(),
            ));
            user.knowledge_set_mut()
                .study_cards_mut_for_test()
                .insert(Ulid::new(), crate::domain::StudyCard::new(card));
        }
        user
    }

    #[tokio::test]
    async fn cleanup_merges_history_once_and_saves_locally() {
        // Arrange
        let repository = CountingRepository {
            inner: InMemoryUserRepository::with_user(user_with_alias_pair()),
            saves: Cell::new(0),
        };

        // Act
        let report = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();

        // Assert
        assert_eq!(report.groups_merged, 1);
        assert_eq!(report.removed.len(), 1);
        assert_eq!(repository.saves.get(), 1);
        let user = repository.get_current_user().await.unwrap().unwrap();
        assert_eq!(user.knowledge_set().study_cards().len(), 1);
        assert!(!user.knowledge_set().deleted_cards().is_empty());
    }
    #[tokio::test]
    async fn cleanup_skips_user_in_onboarding_without_saving() {
        // Arrange
        let repository = CountingRepository {
            inner: InMemoryUserRepository::with_user(User::new(
                "m@e.st".to_string(),
                NativeLanguage::Russian,
                None,
            )),
            saves: Cell::new(0),
        };

        // Act
        let report = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();

        // Assert
        assert_eq!(report.groups_merged, 0);
        assert_eq!(repository.saves.get(), 0);
    }

    #[tokio::test]
    async fn cleanup_without_duplicates_does_not_save() {
        // Arrange
        let mut user = User::new("m@e.st".to_string(), NativeLanguage::Russian, None);
        user.mark_onboarding_completed();
        let repository = CountingRepository {
            inner: InMemoryUserRepository::with_user(user),
            saves: Cell::new(0),
        };

        // Act
        let report = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();

        // Assert
        assert_eq!(report.groups_merged, 0);
        assert_eq!(repository.saves.get(), 0);
    }
    #[tokio::test]
    async fn cleanup_without_a_user_does_nothing() {
        // Arrange
        let repository = CountingRepository {
            inner: InMemoryUserRepository::new(),
            saves: Cell::new(0),
        };

        // Act
        let report = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();

        // Assert
        assert_eq!(report.groups_merged, 0);
        assert_eq!(repository.saves.get(), 0);
    }

    /// The first read is only the onboarding gate. A concurrent import may
    /// land between the two reads: the cleanup must work on the second,
    /// current record rather than resurrect the stale one.
    struct RereadingRepository {
        delegate: CountingRepository,
        stale: std::cell::RefCell<Option<User>>,
        reads: Cell<usize>,
    }

    impl UserRepository for RereadingRepository {
        fn get_current_user(&self) -> impl Future<Output = Result<Option<User>, OrigaError>> {
            let read = self.reads.get();
            self.reads.set(read + 1);
            let stale = self.stale.borrow().clone();
            async move {
                if read == 0 {
                    Ok(stale)
                } else {
                    self.delegate.get_current_user().await
                }
            }
        }

        fn save(&self, user: &User) -> impl Future<Output = Result<(), OrigaError>> {
            self.delegate.save(user)
        }

        fn delete(&self, user_id: Ulid) -> impl Future<Output = Result<(), OrigaError>> {
            self.delegate.delete(user_id)
        }
    }

    #[tokio::test]
    async fn cleanup_uses_the_freshly_reread_user() {
        // Arrange: the gate read sees a deck without duplicates; the second
        // read sees the imported duplicate that must be merged and saved.
        let fresh = user_with_alias_pair();
        let loser_id = fresh
            .knowledge_set()
            .study_cards()
            .keys()
            .copied()
            .find(|id| {
                matches!(
                    fresh.knowledge_set().get_card(*id).unwrap().card(),
                    Card::Vocabulary(vocab) if vocab.word().text() == "祭り"
                )
            })
            .unwrap();
        let mut stale = fresh.clone();
        stale
            .knowledge_set_mut()
            .study_cards_mut_for_test()
            .remove(&loser_id);
        let repository = RereadingRepository {
            delegate: CountingRepository {
                inner: InMemoryUserRepository::with_user(fresh.clone()),
                saves: Cell::new(0),
            },
            stale: std::cell::RefCell::new(Some(stale)),
            reads: Cell::new(0),
        };

        // Act
        let first = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();

        // Assert
        assert_eq!(first.groups_merged, 1);
        assert_eq!(repository.delegate.saves.get(), 1);
        let saved = repository
            .delegate
            .inner
            .get_current_user()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.knowledge_set().study_cards().len(), 1);
    }

    #[tokio::test]
    async fn cleanup_second_run_on_the_saved_state_is_a_noop() {
        // Arrange: the repository already holds the result of the first
        // startup cleanup — one canonical card and a tombstone.
        let repository = CountingRepository {
            inner: InMemoryUserRepository::with_user(user_with_alias_pair()),
            saves: Cell::new(0),
        };
        let first = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();
        assert_eq!(first.groups_merged, 1);

        // Act
        let second = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();

        // Assert
        assert_eq!(second.groups_merged, 0);
        assert!(second.removed.is_empty());
        assert_eq!(repository.saves.get(), 1);
    }

    #[tokio::test]
    async fn cleanup_saves_when_only_example_cards_change() {
        // Arrange: no vocabulary duplicates, but one example card still
        // carries a variant surface that must be rebased to its key. The
        // family card 祭 exists — an example without it stays as typed.
        let mut user = User::new("m@e.st".to_string(), NativeLanguage::Russian, None);
        user.mark_onboarding_completed();
        user.create_card(Card::Vocabulary(VocabularyCard::new(
            Question::new("祭".to_string()).unwrap(),
        )))
        .expect("family card creation must succeed");
        user.knowledge_set_mut().study_cards_mut_for_test().insert(
            Ulid::new(),
            StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
        );
        let repository = CountingRepository {
            inner: InMemoryUserRepository::with_user(user),
            saves: Cell::new(0),
        };

        // Act
        let report = CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
            .unwrap();

        // Assert: the example-only branch is a real local write too.
        assert_eq!(report.groups_merged, 0);
        assert_eq!(report.examples_rebased, 1);
        assert_eq!(repository.saves.get(), 1);
        let saved = repository.inner.get_current_user().await.unwrap().unwrap();
        let example = saved
            .knowledge_set()
            .study_cards()
            .values()
            .find(|sc| matches!(sc.card(), Card::Example(_)))
            .expect("example card must survive");
        assert!(
            matches!(example.card(), Card::Example(card) if card.word() == "祭" && card.sentence_id() == 7)
        );
    }
}
