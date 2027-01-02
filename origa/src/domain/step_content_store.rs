//! Хранилище контента ступеней и правило пересчёта уровня (uwuwu#3164).
//!
//! Контент устанавливается один раз за процесс после загрузки словарей.
//! Пока он не установлен, пересчёт пропускается и сохранённый прогресс
//! показывается как есть (LV-3164-8). Чистая форма правила принимает
//! `Option<&StepContent>` и тестируется без хранилища.

use std::sync::OnceLock;

use super::StepContent;
use super::user::User;

static STEP_CONTENT: OnceLock<StepContent> = OnceLock::new();
static EMPTY_CONTENT: OnceLock<StepContent> = OnceLock::new();

/// Устанавливает контент. `false`: контент уже установлен.
pub fn set_step_content(content: StepContent) -> bool {
    STEP_CONTENT.set(content).is_ok()
}

/// Установленный контент; пустой, пока не установлен.
pub fn step_content_or_default() -> &'static StepContent {
    STEP_CONTENT
        .get()
        .unwrap_or_else(|| EMPTY_CONTENT.get_or_init(StepContent::new))
}

/// Установленный контент; `None`, пока не установлен.
pub fn loaded_step_content() -> Option<&'static StepContent> {
    STEP_CONTENT.get()
}

/// Пересчитывает уровень по переданному контенту и возвращает `true`;
/// без контента уровень не меняет и возвращает `false`.
pub fn recalculate_step_progress(user: &mut User, content: Option<&StepContent>) -> bool {
    let Some(content) = content else {
        return false;
    };
    user.recalculate_step_progress(content);
    true
}

/// Пересчитывает уровень по загруженному контенту; `false`, если контент
/// не загружен.
pub fn recalculate_step_progress_if_loaded(user: &mut User) -> bool {
    let Some(content) = loaded_step_content() else {
        tracing::warn!("Step content not loaded, skipping progress recalculation");
        return false;
    };
    user.recalculate_step_progress(content);
    true
}
