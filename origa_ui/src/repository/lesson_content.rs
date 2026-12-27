//! `LessonContentSource` over the CDN loaders (uwuwu#3104): the lesson
//! build use case reads sentence texts and phrase detail status through
//! this; caches and single-flight stay in the loaders.

use origa::domain::OrigaError;
use origa::traits::LessonContentSource;
use ulid::Ulid;

use crate::loaders::example_loader::load_example_detail;
use crate::loaders::phrase_data_loader::load_phrase_details_batch;

#[derive(Debug, Clone, Copy, Default)]
pub struct LoaderLessonContentSource;

impl LessonContentSource for LoaderLessonContentSource {
    async fn example_sentence_text(&self, sentence_id: u32) -> Result<String, OrigaError> {
        load_example_detail(sentence_id)
            .await
            .map(|detail| detail.text)
    }

    async fn phrase_details_status(&self, ids: &[Ulid]) -> Vec<Result<(), OrigaError>> {
        load_phrase_details_batch(ids)
            .await
            .into_iter()
            .map(|result| result.map(|_| ()))
            .collect()
    }
}
