//! Оценка карточки с созданием готовых фраз (uwuwu#3104, UC-3104-3).
//!
//! Порядок побочных эффектов — слово владельца (27.12.2026): оценка
//! сохраняется первой, фразы второй, переход к следующему слоту после обеих
//! записей. Ошибка оценки не отменяет шаг фраз и возвращается в конце;
//! ошибка шага фраз логируется, наружу не передаётся.

use std::collections::HashSet;

use tracing::warn;
use ulid::Ulid;

use crate::domain::ready_phrases_for_word;
use crate::domain::{Card, CardType, OrigaError, RateMode, Rating, User};
use crate::traits::UserRepository;
use crate::use_cases::{CreatePhraseCardUseCase, RateCardWithSideEffectsUseCase};

pub struct RateCardWithPhraseSeedingUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> RateCardWithPhraseSeedingUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        card_id: Ulid,
        card_type: CardType,
        rate_mode: RateMode,
        rating: Rating,
        grammar_rule_id: Option<Ulid>,
    ) -> Result<(), OrigaError> {
        let rate_result = RateCardWithSideEffectsUseCase::new(self.repository)
            .execute(card_id, rate_mode, rating, grammar_rule_id)
            .await;

        // Early exit before the repository round-trip: phrase creation
        // only applies to vocabulary cards rated Good/Easy. Reading the
        // user here for Kanji/Grammar/Phrase cards delays the slot advance
        // (uwuwu#3104 review, Common 1).
        if rating != Rating::Again && card_type == CardType::Vocabulary {
            self.seed_ready_phrases(card_id).await;
        }

        rate_result
    }

    async fn seed_ready_phrases(&self, card_id: Ulid) {
        let user = match self.repository.get_current_user().await {
            Ok(Some(user)) => user,
            Ok(None) => {
                warn!("Phrase seeding skipped: no current user");
                return;
            },
            Err(e) => {
                warn!(error = ?e, "Phrase seeding skipped: user read failed");
                return;
            },
        };

        let Some(phrase_ids) = ready_phrase_ids(&user, card_id) else {
            return;
        };
        if phrase_ids.is_empty() {
            return;
        }

        if let Err(e) = CreatePhraseCardUseCase::new(self.repository)
            .execute(phrase_ids)
            .await
        {
            warn!(error = ?e, "Failed to create phrase cards");
        }
    }
}

/// Фразы для слова оценённой карточки; `None`, если карточка не словарная
/// или её больше нет в колоде.
fn ready_phrase_ids(user: &User, card_id: Ulid) -> Option<Vec<Ulid>> {
    let study_cards = user.knowledge_set().study_cards();
    let study_card = study_cards.get(&card_id)?;
    let Card::Vocabulary(vocabulary) = study_card.card() else {
        return Some(Vec::new());
    };

    let existing = study_cards
        .values()
        .filter_map(|study_card| match study_card.card() {
            Card::Phrase(phrase_card) => Some(*phrase_card.phrase_id()),
            _ => None,
        })
        .collect::<HashSet<_>>();
    Some(ready_phrases_for_word(
        vocabulary.word().text(),
        study_cards,
        &existing,
    ))
}
