use crate::domain::{DailyLoad, JlptContent, OrigaError};
use crate::traits::UserRepository;
use tracing::info;

/// Пустой импорт сетей (uwuwu#3102): выбор дневной нагрузки сохраняется тем
/// же контрольным пунктом `save_sync`, что и пропуск онбординга.
#[derive(Clone)]
pub struct SaveOnboardingLoadUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> SaveOnboardingLoadUseCase<'a, R> {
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
        if let Some(content) = jlpt {
            user.recalculate_jlpt_progress(content);
        }

        self.repository.save_sync(&user).await?;
        info!(user_id = %user.id(), "Onboarding daily load saved");
        Ok(())
    }
}
