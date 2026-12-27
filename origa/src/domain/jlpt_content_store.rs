//! Хранилище контента JLPT и правило пересчёта прогресса (uwuwu#3104,
//! NFT-3104-12). Механика JLPT под замену, uwuwu#3164: правило собрано в
//! одном месте, чтобы замена его нашла.
//!
//! Контент устанавливается один раз за процесс после загрузки с CDN. Пока
//! он не установлен, пересчёт прогресса пропускается и сохранённый
//! прогресс не меняется. Правило тестируется в чистой форме с параметром
//! `Option<&JlptContent>`: обёртка над хранилищем в потоках тестов
//! гоняется между тестами.

use std::sync::OnceLock;

use super::User;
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

/// Пересчитывает прогресс по переданному контенту и возвращает `true`;
/// без контента прогресс не меняет и возвращает `false`.
pub fn recalculate_jlpt_progress(user: &mut User, content: Option<&JlptContent>) -> bool {
    let Some(content) = content else {
        return false;
    };
    user.recalculate_jlpt_progress(content);
    true
}

/// Пересчитывает прогресс по загруженному контенту; `false`, если контент
/// не загружен.
pub fn recalculate_jlpt_progress_if_loaded(user: &mut User) -> bool {
    let Some(content) = loaded_jlpt_content() else {
        tracing::warn!("JLPT content not loaded, skipping progress recalculation");
        return false;
    };
    let known_count = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|study_card| study_card.memory().is_known_card())
        .count();
    tracing::info!(
        "Recalculating JLPT progress: N5 words={}, N4 words={}, known cards={}",
        content.total_words(super::JapaneseLevel::N5),
        content.total_words(super::JapaneseLevel::N4),
        known_count,
    );
    user.recalculate_jlpt_progress(content);
    true
}
