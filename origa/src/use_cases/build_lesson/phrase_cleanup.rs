//! Чистка пропавших фраз урока (uwuwu#3104, UC-3104-4; политика #540):
//! фраза, чей чанк отсутствует навсегда, удаляется из урока и колоды;
//! фраза с временным сбоем остаётся в уроке. Ошибка чтения пользователя
//! или сохранения логируется, урок публикуется.

use std::collections::HashSet;

use tracing::warn;
use ulid::Ulid;

use crate::domain::{Card, LessonCard, LessonData};
use crate::use_cases::{classify_orphaned_phrases, delete_phrase_cards_by_phrase_ids};

use super::BuildLessonUseCase;
use crate::traits::{LessonContentSource, UserRepository};

impl<R: UserRepository, C: LessonContentSource> BuildLessonUseCase<'_, R, C> {
    /// Удаляет из урока и колоды карты фраз с безвозвратно потерянными
    /// деталями. Возвращает число удалённых из урока карт.
    pub(crate) async fn drop_permanently_missing_phrases(&self, lesson: &mut LessonData) -> usize {
        let phrase_ids = lesson_phrase_ids(lesson);
        if phrase_ids.is_empty() {
            return 0;
        }

        let results = self.source.phrase_details_status(&phrase_ids).await;
        let failed = failed_phrase_ids(&phrase_ids, &results);
        if failed.is_empty() {
            return 0;
        }

        let (permanent, _transient) = classify_orphaned_phrases(&failed);
        let deleted_from_lesson = retain_loaded_phrases(&mut lesson.cards, &permanent);
        if deleted_from_lesson.is_empty() {
            warn!(
                count = failed.len(),
                "Kept transient-failed phrases in the lesson (details still arriving; nothing deleted)"
            );
            return 0;
        }

        match self.repository.get_current_user().await {
            Ok(Some(mut user)) => {
                let deleted = delete_phrase_cards_by_phrase_ids(&mut user, &permanent);
                if deleted > 0 {
                    if let Err(e) = self.repository.save(&user).await {
                        warn!("Failed to save user after phrase cleanup: {e}");
                    }
                }
            },
            Ok(None) => warn!("Phrase cleanup degraded: no current user"),
            Err(e) => warn!("Phrase cleanup degraded: user read failed: {e}"),
        }

        warn!(
            deleted = deleted_from_lesson.len(),
            phrase_ids = ?permanent.iter().take(5).collect::<Vec<_>>(),
            "Removed permanently missing phrase cards from user deck"
        );
        deleted_from_lesson.len()
    }
}

fn lesson_phrase_ids(lesson: &LessonData) -> Vec<Ulid> {
    lesson
        .cards
        .iter()
        .filter_map(|(_, lesson_card)| match lesson_card.view().card() {
            Card::Phrase(phrase_card) => Some(*phrase_card.phrase_id()),
            _ => None,
        })
        .collect()
}

/// Id фраз, чья загрузка деталей вернула ошибку. `results` выровнен с
/// `phrase_ids` поэлементно.
pub(crate) fn failed_phrase_ids<T, E>(phrase_ids: &[Ulid], results: &[Result<T, E>]) -> Vec<Ulid> {
    phrase_ids
        .iter()
        .zip(results.iter())
        .filter_map(|(id, result)| result.as_ref().err().map(|_| *id))
        .collect()
}

/// Убирает из урока карты фраз с безвозвратно потерянными деталями.
/// Возвращает id удалённых слотов.
///
/// Инвариант: `permanent` — подмножество неудавшихся id, классифицированных
/// `classify_orphaned_phrases`.
pub(crate) fn retain_loaded_phrases(
    cards: &mut Vec<(Ulid, LessonCard)>,
    permanent: &HashSet<Ulid>,
) -> Vec<Ulid> {
    let mut removed_card_ids: Vec<Ulid> = Vec::new();
    cards.retain(|(card_id, lesson_card)| {
        if let Card::Phrase(phrase_card) = lesson_card.view().card() {
            if permanent.contains(phrase_card.phrase_id()) {
                removed_card_ids.push(*card_id);
                return false;
            }
        }
        true
    });
    removed_card_ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{LessonCardView, PhraseCard};

    pub(super) fn phrase_slot(phrase_id: Ulid) -> (Ulid, LessonCard) {
        let card_id = Ulid::new();
        (
            card_id,
            LessonCard::new(
                card_id,
                LessonCardView::Normal(Card::Phrase(PhraseCard::new(phrase_id))),
                false,
            ),
        )
    }

    #[test]
    fn failed_phrase_ids_picks_only_errored_positions() {
        // Arrange
        let a = Ulid::new();
        let b = Ulid::new();
        let c = Ulid::new();
        let results = vec![Ok::<(), String>(()), Err("boom".to_string()), Ok(())];

        // Act
        let failed = failed_phrase_ids(&[a, b, c], &results);

        // Assert
        assert_eq!(failed, vec![b]);
    }

    #[test]
    fn failed_phrase_ids_empty_when_all_loaded() {
        // Arrange
        let a = Ulid::new();
        let results = vec![Ok::<(), String>(())];

        // Act
        let failed = failed_phrase_ids(&[a], &results);

        // Assert
        assert!(failed.is_empty());
    }

    #[test]
    fn retain_loaded_phrases_drops_permanent_keeps_transient() {
        // Arrange
        let permanent_id = Ulid::new();
        let transient_id = Ulid::new();
        let permanent = phrase_slot(permanent_id);
        let transient = phrase_slot(transient_id);
        let mut cards = vec![permanent.clone(), transient.clone()];
        let mut permanent_set = HashSet::new();
        permanent_set.insert(permanent_id);

        // Act
        let removed = retain_loaded_phrases(&mut cards, &permanent_set);

        // Assert
        assert_eq!(removed, vec![permanent.0]);
        let remaining_phrase_ids: HashSet<Ulid> = cards
            .iter()
            .filter_map(|(_, lc)| match lc.view().card() {
                Card::Phrase(pc) => Some(*pc.phrase_id()),
                _ => None,
            })
            .collect();
        assert_eq!(remaining_phrase_ids, HashSet::from([transient_id]));
    }

    #[test]
    fn retain_loaded_phrases_noop_on_empty_permanent_set() {
        // Arrange
        let mut cards = vec![phrase_slot(Ulid::new()), phrase_slot(Ulid::new())];

        // Act
        let removed = retain_loaded_phrases(&mut cards, &HashSet::new());

        // Assert
        assert!(removed.is_empty());
        assert_eq!(cards.len(), 2);
    }
}
