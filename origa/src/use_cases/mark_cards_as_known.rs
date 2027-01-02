use crate::domain::{OrigaError, StepContent};
use crate::traits::UserRepository;
use tracing::{debug, info, warn};
use ulid::Ulid;

/// Массовое «Знаю» онбординга (uwuwu#3102, пункт 6 аудита): одна запись
/// пользователя на весь остаток очереди скоринга.
///
/// Отличается от одиночного [`super::MarkCardAsKnownUseCase`]: карта с
/// не новой памятью пропускается, а при переданном `StepContent` прогресс
/// JLPT пересчитывается до сохранения.
#[derive(Clone)]
pub struct MarkCardsAsKnownUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> MarkCardsAsKnownUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    /// Отмечает новые карты из `card_ids` известными и сохраняет пользователя
    /// один раз. Возвращает число отмеченных карт.
    pub async fn execute(
        &self,
        card_ids: &[Ulid],
        steps: Option<&StepContent>,
    ) -> Result<usize, OrigaError> {
        let mut user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        let mut marked = 0;
        for card_id in card_ids {
            let is_new = user
                .knowledge_set()
                .get_card(*card_id)
                .is_some_and(|study_card| study_card.memory().is_new());
            if !is_new {
                debug!(card_id = %card_id, "Batch mark-all skips a non-new card");
                continue;
            }
            match user.mark_card_as_known(*card_id) {
                Ok(()) => marked += 1,
                Err(error) => {
                    warn!(card_id = %card_id, error = ?error, "Batch mark-all failed for a card")
                },
            }
        }

        if let Some(content) = steps {
            user.recalculate_step_progress(content);
        }

        self.repository.save(&user).await?;
        info!(marked, total = card_ids.len(), "Batch mark-all applied");
        Ok(marked)
    }
}
