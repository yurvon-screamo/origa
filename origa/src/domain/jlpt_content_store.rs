//! Хранилище контента JLPT (uwuwu#3104). После uwuwu#3164 контент JLPT
//! читают онбординг и бэкенд; прогресс приложения живёт на ступенях
//! (`step_content_store`).

use std::sync::OnceLock;

use super::jlpt_content::JlptContent;

static JLPT_CONTENT: OnceLock<JlptContent> = OnceLock::new();
static EMPTY_CONTENT: OnceLock<JlptContent> = OnceLock::new();

/// Устанавливает контент. `false`: контент уже установлен.
pub fn set_jlpt_content(content: JlptContent) -> bool {
    JLPT_CONTENT.set(content).is_ok()
}

/// Установленный контент; пустой, пока не установлен.
pub fn jlpt_content_or_default() -> &'static JlptContent {
    JLPT_CONTENT
        .get()
        .unwrap_or_else(|| EMPTY_CONTENT.get_or_init(JlptContent::new))
}

/// Установленный контент; `None`, пока не установлен.
pub fn loaded_jlpt_content() -> Option<&'static JlptContent> {
    JLPT_CONTENT.get()
}
