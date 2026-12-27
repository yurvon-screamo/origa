use crate::domain::{DailyLoad, JlptContent, ONBOARDING_SKIPPED_KEY, OrigaError};
use crate::traits::UserRepository;
use tracing::info;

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
        jlpt: Option<&JlptContent>,
    ) -> Result<(), OrigaError> {
        let mut user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        user.set_daily_load(daily_load);
        user.mark_set_as_imported(ONBOARDING_SKIPPED_KEY.to_string());
        if let Some(content) = jlpt {
            user.recalculate_jlpt_progress(content);
        }

        self.repository.save_sync(&user).await?;
        info!(user_id = %user.id(), "Onboarding skipped");
        Ok(())
    }
}
