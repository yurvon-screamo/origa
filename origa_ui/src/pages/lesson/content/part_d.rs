//! Acquaintance hand selection for the lesson load effect, extracted without behavior change (uwuwu#3493).

use super::*;

use origa::domain::LessonRandomizer;
use origa::domain::NativeLanguage;

/// Selects the acquaintance hand for this load and returns the advanced
/// randomizer with the hand order and user snapshot.
#[allow(clippy::too_many_arguments)]
pub(super) async fn select_acquaintance_hand(
    repo: HybridUserRepository,
    lesson_query: &StoredValue<String>,
    _resolved_mode: &StoredValue<LessonMode>,
) -> (
    LessonRandomizer,
    Vec<Ulid>,
    Option<origa::domain::User>,
    &'static origa::domain::JlptContent,
) {
    let mut hand_randomizer = lesson_query
        .with_value(|query| super::super::lesson_seed::lesson_acquaintance_randomizer(query));

    let jlpt_content = crate::loaders::get_jlpt_content();

    // Рука знакомства — только нормальный урок: спец-режим практики
    // грамматики строится по конкретному правилу и новые карты
    // не вводит.
    #[cfg(feature = "grammar_practice_lesson_mode")]
    let is_gated_practice_mode = matches!(
        _resolved_mode.get_value(),
        LessonMode::GrammarPractice { .. }
    );
    #[cfg(not(feature = "grammar_practice_lesson_mode"))]
    let is_gated_practice_mode = false;

    let (hand_order, hand_user_snapshot) = if is_gated_practice_mode {
        (Vec::new(), None)
    } else {
        let select_hand = SelectAcquaintanceHandUseCase::new(&repo);
        let hand_selection = select_hand
            .execute(jlpt_content, &mut hand_randomizer)
            .await;
        match hand_selection {
            Ok(Some(ids)) if !ids.is_empty() => match repo.get_current_user().await {
                Ok(Some(user)) => (ids, Some(user)),
                other => {
                    tracing::error!("Acquaintance hand skipped: user unavailable ({other:?})");
                    (Vec::new(), None)
                },
            },
            // Легитимная пустота: пул исчерпан или лимит дня.
            Ok(_) => {
                tracing::debug!("Acquaintance hand: pool empty or limit exhausted");
                (Vec::new(), None)
            },
            Err(e) => {
                tracing::error!("Acquaintance hand selection failed: {e}");
                (Vec::new(), None)
            },
        }
    };
    (
        hand_randomizer,
        hand_order,
        hand_user_snapshot,
        jlpt_content,
    )
}

/// Builds and publishes the acquaintance hand slides when a hand was
/// selected, fenced by the disposed sentinel.
pub(super) fn publish_built_hand(
    hand_order: &[Ulid],
    hand_user_snapshot: &Option<origa::domain::User>,
    native_language: RwSignal<NativeLanguage>,
    i18n: &leptos_i18n::I18nContext<crate::i18n::Locale>,
    acq_state_signal: RwSignal<AcquaintanceState>,
    acq_slides_signal: RwSignal<Vec<AcquaintanceSlideData>>,
    is_disposed: StoredValue<()>,
) {
    if !hand_order.is_empty() {
        // Hand build reads native_language after the selection
        // awaits — fence the disposed window.
        if is_disposed.is_disposed() {
            return;
        }
        if let Some(user) = &hand_user_snapshot {
            let pairs: Vec<(Ulid, origa::domain::CardType)> = hand_order
                .iter()
                .filter_map(|card_id| {
                    user.knowledge_set().get_card(*card_id).map(|study_card| {
                        (*card_id, origa::domain::CardType::from(study_card.card()))
                    })
                })
                .collect();
            let built_hand = origa::domain::AcquaintanceHand::new(pairs);
            if let Err(e) = &built_hand {
                tracing::error!("Acquaintance hand build failed: {e}");
            }
            if let Ok(hand) = built_hand {
                let slides = build_acquaintance_slides(
                    user,
                    &hand.presentation_order(),
                    native_language.get_untracked(),
                    i18n,
                );
                acq_state_signal.update(|state| state.start_new_hand(hand));
                acq_slides_signal.set(slides);
            }
        }
    }
}
