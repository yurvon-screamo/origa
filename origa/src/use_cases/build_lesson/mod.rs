//! Сборка урока после отбора карт (uwuwu#3104, UC-3104-4).
//!
//! Порядок шагов — слово владельца (27.12.2026): отбор карт, выбор
//! примеров для премьер, чистка пропавших фраз, пересборка показов фраз.
//! Ошибка отбора возвращается наружу; ошибки остальных шагов логируются,
//! урок собирается и публикуется.

use std::collections::HashSet;

use tracing::{debug, warn};

use crate::dictionary::example::get_word_example_refs;
use crate::domain::{
    Card, ExampleCandidate, JlptContent, LessonCard, LessonCardView, LessonData, LessonRandomizer,
    NativeLanguage, NewCardPolicy, OrigaError, User, count_unknown_words, deck_vocabulary_words,
    pick_easiest_example, refresh_phrase_views,
};
use crate::traits::{LessonContentSource, UserRepository};
use crate::use_cases::SelectCardsToLessonUseCase;

mod phrase_cleanup;

/// Собранный урок и число фраз, удалённых из колоды на шаге чистки.
#[derive(Debug)]
pub struct BuiltLesson {
    pub lesson: LessonData,
    pub removed_phrase_cards: usize,
}

pub struct BuildLessonUseCase<'a, R: UserRepository, C: LessonContentSource> {
    repository: &'a R,
    source: &'a C,
}

impl<'a, R: UserRepository, C: LessonContentSource> BuildLessonUseCase<'a, R, C> {
    pub fn new(repository: &'a R, source: &'a C) -> Self {
        Self { repository, source }
    }

    pub async fn execute(
        &self,
        policy: NewCardPolicy,
        content: &JlptContent,
        randomizer: &mut LessonRandomizer,
        native_language: NativeLanguage,
    ) -> Result<BuiltLesson, OrigaError> {
        let mut lesson = SelectCardsToLessonUseCase::new(self.repository)
            .execute(policy, content, randomizer)
            .await?;

        self.pick_easiest_examples(&mut lesson).await;
        let removed_phrase_cards = self.drop_permanently_missing_phrases(&mut lesson).await;
        self.refresh_phrase_views(&mut lesson, native_language, randomizer)
            .await;

        Ok(BuiltLesson {
            lesson,
            removed_phrase_cards,
        })
    }

    /// Для каждой премьеры примера словарной карты с двумя и более
    /// примерами слова переносит слот на предложение с наименьшим числом
    /// неизвестных слов.
    async fn pick_easiest_examples(&self, lesson: &mut LessonData) {
        let Some(user) = self.read_user().await else {
            warn!("Easiest-example pick degraded: user unavailable");
            return;
        };
        let known = deck_vocabulary_words(user.knowledge_set().study_cards());

        let premieres: Vec<(String, Vec<ExampleCandidate>)> = lesson
            .cards
            .iter()
            .filter_map(|(_, lesson_card)| match lesson_card.view() {
                LessonCardView::Example {
                    card: Card::Vocabulary(vocabulary),
                    premiere: true,
                    ..
                } => Some((
                    vocabulary.word().text().to_string(),
                    get_word_example_refs(vocabulary.word().text())
                        .iter()
                        .map(|example_ref| ExampleCandidate {
                            sentence_id: example_ref.sentence_id(),
                            start: example_ref.start(),
                            end: example_ref.end(),
                        })
                        .collect(),
                )),
                _ => None,
            })
            .collect();

        for (word, refs) in premieres {
            self.retarget_premieres(lesson, &word, &refs, &known).await;
        }
    }

    /// Шаг выбора примера для одного слова; `refs` — его кандидаты
    /// в порядке индекса. Кандидат, текст
    /// которого не прочитан, пропускается.
    pub(crate) async fn retarget_premieres(
        &self,
        lesson: &mut LessonData,
        word: &str,
        refs: &[ExampleCandidate],
        known: &HashSet<String>,
    ) {
        if refs.len() < 2 {
            return; // nothing to choose from — keep the rng pick
        }

        let mut candidates = Vec::with_capacity(refs.len());
        for candidate in refs {
            let Ok(text) = self
                .source
                .example_sentence_text(candidate.sentence_id)
                .await
            else {
                continue;
            };
            candidates.push((*candidate, count_unknown_words(&text, known)));
        }

        let Some(best) = pick_easiest_example(candidates) else {
            return;
        };

        for (slot_id, lesson_card) in lesson.cards.iter_mut() {
            let LessonCardView::Example {
                card,
                sentence_id,
                premiere: true,
                ..
            } = lesson_card.view()
            else {
                continue;
            };
            if !matches!(card, Card::Vocabulary(vocabulary) if vocabulary.word().text() == word) {
                continue;
            }
            if best.sentence_id != *sentence_id {
                let short_term = lesson_card.is_short_term();
                *lesson_card = LessonCard::new(
                    *slot_id,
                    LessonCardView::Example {
                        card: card.clone(),
                        sentence_id: best.sentence_id,
                        start: best.start,
                        end: best.end,
                        premiere: true,
                        // A premiere is always text (first encounter).
                        audio: false,
                    },
                    short_term,
                );
            }
        }
    }

    /// Пересобирает показы фраз, когда их детали уже в кэше.
    pub(crate) async fn refresh_phrase_views(
        &self,
        lesson: &mut LessonData,
        native_language: NativeLanguage,
        randomizer: &mut LessonRandomizer,
    ) {
        let refreshed = match self.read_user().await {
            Some(user) => {
                refresh_phrase_views(lesson, user.knowledge_set(), native_language, randomizer)
            },
            None => {
                debug!("phrase view refresh skipped: user unavailable");
                0
            },
        };
        debug!(views = refreshed, "phrase views refreshed");
    }

    async fn read_user(&self) -> Option<User> {
        match self.repository.get_current_user().await {
            Ok(Some(user)) => Some(user),
            Ok(None) => None,
            Err(e) => {
                warn!(error = ?e, "Lesson build step degraded: user read failed");
                None
            },
        }
    }
}
