//! Cache warm-up for the example sentences of a built lesson.
//!
//! The choice of the easiest example for a premiere companion (#528) is a
//! domain rule served by `BuildLessonUseCase` (uwuwu#3104): it retargets
//! the slot to the sentence with the fewest unknown words; a tie keeps
//! the first candidate in index order.

use origa::domain::LessonCard;
use origa::domain::LessonCardView;

use crate::loaders::example_loader::load_example_detail;

/// #528 offline fix: warm the sentence cache for every example slot of
/// the built lesson (premieres retargeted above + due reviews), so card
/// renders during the lesson never wait on the network.
pub fn prefetch_example_sentences(lesson_cards: &[(ulid::Ulid, LessonCard)]) {
    for (_, lesson_card) in lesson_cards {
        if let LessonCardView::Example { sentence_id, .. } = lesson_card.view() {
            let sid = *sentence_id;
            leptos::task::spawn_local(async move {
                if let Err(e) = load_example_detail(sid).await {
                    tracing::debug!(sid, error = ?e, "Example prefetch failed (cache-only)");
                }
            });
        }
    }
}
