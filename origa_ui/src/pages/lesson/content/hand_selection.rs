//! Acquaintance hand selection and slide publication for one load.
//!
//! select_acquaintance_hand runs the selection use case (unless the
//! gated grammar-practice mode forbids a hand) and snapshots the user;
//! publish_built_hand builds the hand's slides and installs them in
//! the context. The randomizer stream stays local until selection
//! advances it, then the caller publishes it in one set_randomizers.

use leptos::prelude::*;
use origa::traits::UserRepository;
use origa::use_cases::SelectAcquaintanceHandUseCase;
use ulid::Ulid;

use super::super::acquaintance_slides::build_acquaintance_slides;
use super::super::acquaintance_state::{AcquaintanceSlideData, AcquaintanceState};
use super::super::lesson_state::LessonMode;
use crate::repository::HybridUserRepository;

/// One acquaintance-hand selection for this load: build the hand
/// randomizer stream, run the selection use case unless the gated
/// grammar-practice mode forbids a hand, and snapshot the user for
/// the slide build. Returns the advanced randomizer (published into
/// the context by the caller), the hand order, the snapshot and the
/// JLPT content the lesson build reuses.
pub(super) async fn select_acquaintance_hand(
    repo: &HybridUserRepository,
    lesson_query: &StoredValue<String>,
    _resolved_mode: &StoredValue<LessonMode>,
) -> (
    origa::domain::LessonRandomizer,
    Vec<Ulid>,
    Option<origa::domain::User>,
    &'static origa::domain::JlptContent,
) {
    // Поток знакомства этого запуска сборки живёт локально до
    // подбора руки: execute держит его через свои await'ы, а
    // блокировка носителя контекста через await пережила бы
    // чужие блокировки. После подбора продвинутый поток одной
    // установкой уходит в контекст — витки продолжат тот же
    // стрим. Свежий экземпляр на каждый запуск эффекта: как
    // уроковый рандомайзер ниже, вторая рука сессии получает
    // тот же поток, что свежий вход с тем же seed.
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
        let select_hand = SelectAcquaintanceHandUseCase::new(repo);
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

/// Build the acquaintance hand's slides and publish them into the
/// context (state + slides in one go). Returns false when a disposed
/// guard fired — the caller must stop the load there.
pub(super) fn publish_built_hand(
    hand_order: &[Ulid],
    hand_user_snapshot: &Option<origa::domain::User>,
    native_language: RwSignal<origa::domain::NativeLanguage>,
    i18n: &leptos_i18n::I18nContext<crate::i18n::Locale>,
    acq_state_signal: RwSignal<AcquaintanceState>,
    acq_slides_signal: RwSignal<Vec<AcquaintanceSlideData>>,
    is_disposed: StoredValue<()>,
) -> bool {
    if !hand_order.is_empty() {
        // Hand build reads native_language after the selection
        // awaits — fence the disposed window.
        if is_disposed.is_disposed() {
            return false;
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
    true
}
