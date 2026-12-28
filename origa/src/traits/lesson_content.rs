use std::future::Future;

use ulid::Ulid;

use crate::domain::OrigaError;

/// Данные примеров и фраз, которые сборка урока читает с CDN. Реализация
/// живёт поверх загрузчиков с их кэшами; правило сборки от неё не зависит.
pub trait LessonContentSource {
    fn example_sentence_text(
        &self,
        sentence_id: u32,
    ) -> impl Future<Output = Result<String, OrigaError>>;

    /// Результаты деталей фраз, выровненные по `ids`.
    fn phrase_details_status(
        &self,
        ids: &[Ulid],
    ) -> impl Future<Output = Vec<Result<(), OrigaError>>>;
}
