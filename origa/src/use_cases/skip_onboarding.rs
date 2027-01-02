use crate::domain::{DailyLoad, ONBOARDING_SKIPPED_KEY, OrigaError, StepContent, User};
use crate::traits::UserRepository;
use tracing::info;

/// The current user for an onboarding profile write. A failed read
/// (`CurrentUserLoad`) is kept apart from a missing record
/// (`CurrentUserNotExist`) and from a failed save: the UI reports only the
/// save failure to the user (uwuwu#3102).
pub(crate) async fn current_user(repository: &impl UserRepository) -> Result<User, OrigaError> {
    repository
        .get_current_user()
        .await
        .map_err(|error| OrigaError::CurrentUserLoad {
            reason: error.to_string(),
        })?
        .ok_or(OrigaError::CurrentUserNotExist)
}

/// Онбординг пропущен (uwuwu#3102, проверка «8 строк»): дневная нагрузка и
/// отметка пропуска записываются одним `save_sync`.
#[derive(Clone)]
pub struct SkipOnboardingUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> SkipOnboardingUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        daily_load: DailyLoad,
        steps: Option<&StepContent>,
    ) -> Result<(), OrigaError> {
        let mut user = current_user(self.repository).await?;

        user.set_daily_load(daily_load);
        user.mark_set_as_imported(ONBOARDING_SKIPPED_KEY.to_string());
        if let Some(content) = steps {
            user.recalculate_step_progress(content);
        }

        self.repository.save_sync(&user).await?;
        info!(user_id = %user.id(), "Onboarding skipped");
        Ok(())
    }
}
