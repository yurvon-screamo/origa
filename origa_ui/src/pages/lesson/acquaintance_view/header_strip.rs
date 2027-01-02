//! The hand progress strip in the lesson header.

use super::super::acquaintance_state::{AcquaintanceContext, AcquaintanceStage};
use super::super::hand_progress_strip::{HandProgressStrip, presentation_fill};
use crate::i18n::*;
use leptos::prelude::*;

/// скрыт, его место занимает полоса руки — прогресс не съедает полезную
/// высоту карточки. Кнопка озвучки живёт НЕ здесь, а в ряду тегов
/// AcquaintanceView: появляясь рядом с полосой, она меняла ширину
/// контейнера и полоса прыгала между картами (баг-репорт).
#[component]
pub(crate) fn AcquaintanceHeaderStrip() -> impl IntoView {
    let i18n = use_i18n();
    let ctx_stored = StoredValue::new(expect_context::<AcquaintanceContext>());

    let total = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        ctx.state
            .with(|state| state.hand.as_ref().map(|h| h.len()).unwrap_or(0))
    });

    // Прогресс полосы — единственный индикатор во время знакомства:
    // в показе ячейки заполняются по пройденным слайдам, в тренировке —
    // успешными ответами каждой карты в текущей подфазе.
    let progress = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let Some(hand) = state.hand.as_ref() else {
            return Vec::new();
        };
        let subphase = hand.subphase();
        if state.stage == AcquaintanceStage::Presentation {
            return presentation_fill(hand.len(), state.slide_index)
                .into_iter()
                .zip(hand.presentation_order().iter())
                .map(|(fill, card_id)| {
                    // Выведенная («Уже знаю») карта схлопывает ячейку.
                    if hand.entry(*card_id).is_some_and(|entry| entry.is_retired()) {
                        u8::MAX
                    } else {
                        fill
                    }
                })
                .collect();
        }
        hand.presentation_order()
            .iter()
            .map(|card_id| match hand.entry(*card_id) {
                Some(entry) if entry.is_retired() => u8::MAX,
                Some(entry) => entry.progress_in(subphase),
                None => 0,
            })
            .collect()
    });

    // Видимая подпись полосы — только позиция показа на этапе
    // презентации; на тренировке ячейки говорят сами (uwuwu#3495).
    let strip_label = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let Some(hand) = state.hand.as_ref() else {
            return String::new();
        };
        let total = hand.len();
        let keys = i18n.get_keys().acquaintance();
        match state.stage {
            AcquaintanceStage::Presentation => format!(
                "{} {}/{}",
                keys.strip_presentation().inner(),
                (state.slide_index + 1).min(total.max(1)),
                total
            ),
            AcquaintanceStage::Training => String::new(),
            AcquaintanceStage::Completed | AcquaintanceStage::Inactive => String::new(),
        }
    });

    // Имя полосы для скринридера: на тренировке видимой подписи нет,
    // поэтому имя даёт отдельный сигнал (uwuwu#3495).
    let strip_aria = Signal::derive(move || match ctx_stored.get_value().state.get().stage {
        AcquaintanceStage::Presentation => strip_label.get(),
        AcquaintanceStage::Training => i18n
            .get_keys()
            .acquaintance()
            .strip_training()
            .inner()
            .to_string(),
        AcquaintanceStage::Completed | AcquaintanceStage::Inactive => String::new(),
    });

    view! {
        <HandProgressStrip total progress label=strip_label aria_label=strip_aria />
    }
}
