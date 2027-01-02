//! Action bar of the presentation stage: advance, «already know»
//! (mark-known + replacement from the pool), and Space-to-advance.

use super::super::acquaintance_keyboard::{AcquaintanceKeyAction, resolve_key_action};
use super::super::acquaintance_slides::build_acquaintance_slides;
use super::super::acquaintance_state::{AcquaintanceContext, AcquaintanceStage};
use super::super::keyboard_handler::is_typing_target;
use crate::i18n::*;
use crate::repository::HybridUserRepository;
use crate::ui_components::{Button, ButtonVariant, ConfirmModal};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_use::use_event_listener;
use origa::traits::UserRepository;
use origa::use_cases::{MarkCardAsKnownUseCase, TakeAcquaintanceReplacementUseCase};
use ulid::Ulid;

/// The «already know» save: mark the card known off the daily limit,
/// then swap a replacement from the pool into its slot (or retire it
/// when the pool is empty) and rebuild the slides so the user meets
/// the new card in place. Split-lifetime task: the mark-known use case
/// is user intent and commits even if the user leaves mid-save
/// (unscoped); everything after the first await is UI for this mount
/// only, fenced by `disposed` guards before every post-await signal
/// read that used to panic on a disposed owner.
async fn run_yes_know(
    repo: HybridUserRepository,
    ctx: AcquaintanceContext,
    i18n: leptos_i18n::I18nContext<crate::i18n::Locale>,
    disposed: StoredValue<()>,
    known_in_flight: RwSignal<bool>,
    mark_known_and_advance: Callback<Ulid>,
    card_id: Ulid,
) {
    // «Уже знаю» идёт существующим механизмом mark-as-known и не
    // тратит дневной лимит.
    if let Err(e) = MarkCardAsKnownUseCase::new(&repo).execute(card_id).await {
        tracing::error!("Mark-as-known failed for {card_id}: {e}");
    }

    // Дальше — только UI этого монтирования: замена карты в руке
    // и пересборка слайдов. Страница умерла — выходим до чтений.
    if disposed.is_disposed() {
        return;
    }

    // Замена: слот выбывшей карты занимает новая карта из пула —
    // рука не уменьшается («Уже знаю»).
    let exclude: Vec<Ulid> = ctx
        .state
        .get_untracked()
        .hand
        .as_ref()
        .map(|hand| hand.presentation_order())
        .unwrap_or_default();
    let jlpt_content = crate::loaders::get_jlpt_content();
    let replacement = match TakeAcquaintanceReplacementUseCase::new(&repo)
        .execute(jlpt_content, &exclude)
        .await
    {
        Ok(replacement) => replacement,
        // Деградация до «пула пуст» обязана оставлять след:
        // иначе прод-инцидент «замена не работает» недиагностируем.
        Err(e) => {
            tracing::error!("Acquaintance replacement lookup failed: {e}");
            None
        },
    };

    if disposed.is_disposed() {
        return;
    }

    let Some((new_id, new_type)) = replacement else {
        // Пул пуст: прежнее поведение — карта выбывает, рука
        // уменьшается.
        mark_known_and_advance.run(card_id);
        known_in_flight.set(false);
        return;
    };

    // update() (не try_update): Memo-гейт шапки уже защищает от
    // перемонтирования, а подписчики (полоса/теги) получают
    // уведомление о замене честно.
    ctx.state.update(|state| {
        let outcome = state
            .hand
            .as_mut()
            .map(|hand| hand.offer_replacement(card_id, new_id, new_type));
        if let Some(Err(e)) = outcome {
            tracing::error!("Acquaintance replacement rejected: {e}");
        }
    });
    let replaced = ctx.state.with_untracked(|state| {
        state
            .hand
            .as_ref()
            .is_some_and(|hand| hand.entry(new_id).is_some())
    });
    if !replaced {
        mark_known_and_advance.run(card_id);
        known_in_flight.set(false);
        return;
    }

    // Слайд новой карты — на месте выбывшей: юзер остаётся на
    // позиции и знакомится с новой картой сразу.
    if let Ok(Some(user)) = repo.get_current_user().await {
        if disposed.is_disposed() {
            return;
        }
        let order = ctx
            .state
            .get_untracked()
            .hand
            .map(|hand| hand.presentation_order())
            .unwrap_or_default();
        let slides =
            build_acquaintance_slides(&user, &order, ctx.native_language.get_untracked(), &i18n);
        ctx.slides.set(slides);
    }
    known_in_flight.set(false);
}

#[component]
pub(super) fn ActionBar(ctx: AcquaintanceContext) -> impl IntoView {
    let i18n = use_i18n();
    let confirm_open = RwSignal::new(false);

    let advance = Callback::new(move |_: ()| {
        ctx.state.update(|state| {
            if state.advance_presentation() {
                state.stage = AcquaintanceStage::Training;
            }
        });
    });

    let mark_known_and_advance = {
        let ctx = ctx.clone();
        Callback::new(move |card_id: Ulid| {
            let mut complete_now = false;
            ctx.state.update(|state| {
                state.skipped_ids.insert(card_id);
                // Карта выбывает из руки: критерий считается выполненным,
                // тренировка и подфазы её больше не ждут.
                if let Some(hand) = state.hand.as_mut() {
                    hand.retire_card(card_id);
                }
                if state.advance_presentation() {
                    // Активных карт не осталось — рука закрывается без тренировки:
                    // сценарий «все карты отмечены известными».
                    complete_now = !state.hand.as_ref().is_some_and(|hand| {
                        hand.presentation_order()
                            .iter()
                            .any(|id| hand.entry(*id).is_some_and(|e| !e.is_retired()))
                    });
                    if !complete_now {
                        state.stage = AcquaintanceStage::Training;
                    }
                }
            });
            if complete_now {
                ctx.complete_hand();
            }
        })
    };

    let repo_stored = StoredValue::new(ctx.repository.clone());
    // Защита от двойного клика «Да, знаю» на время асинхронной записи.
    let known_in_flight = RwSignal::new(false);
    // Dispose-сентинел ActionBar: true после смерти owner'а этого монтирования
    // (паттерн content.rs / ocr ctx.disposed).
    let disposed = StoredValue::new(());
    let on_yes_know = {
        let ctx_for_replace = ctx.clone();
        Callback::new(move |_: ()| {
            if known_in_flight.get_untracked() {
                return;
            }
            let index = ctx.state.get_untracked().slide_index;
            let Some(card_id) = ctx
                .slides
                .get_untracked()
                .get(index)
                .map(|slide| slide.card_id())
            else {
                return;
            };
            known_in_flight.set(true);
            let repo = repo_stored.get_value();
            // Split-lifetime task (disposed-signal fix): the mark-known
            // use case is user intent and must commit even if the user
            // leaves the lesson mid-save — so the task stays unscoped.
            // Everything after the first await is UI for THIS mount only;
            // each `disposed` guard below fences the post-await signal
            // reads (state/native_language) that used to panic with
            // "Tried to access a reactive value that has already been
            // disposed" when the task outlived the page.
            spawn_local(run_yes_know(
                repo,
                ctx_for_replace.clone(),
                i18n,
                disposed,
                known_in_flight,
                mark_known_and_advance,
                card_id,
            ));
            confirm_open.set(false);
        })
    };

    // Space = «Дальше» в показе.
    let kb_ctx = StoredValue::new(ctx.clone());
    // Окно финиша (все карты выведены, рука закрывается): кнопки показа
    // скрыты, Space не листает — иначе advance при пустой активной руке
    // уводил бы в пустую тренировку поверх ждущего экрана завершения.
    let hand_finishing = Signal::derive(move || {
        let ctx = kb_ctx.get_value();
        ctx.state.with(|state| state.hand_finishing)
    });
    let _ = use_event_listener(document(), leptos::ev::keydown, move |ev| {
        if is_typing_target(ev.target().as_ref()) {
            return;
        }
        let ctx = kb_ctx.get_value();
        if ctx.state.with_untracked(|state| state.hand_finishing) {
            return;
        }
        let stage = ctx.state.get().stage;
        // Аудио-фронта в показе не бывает (он — только Reverse-подфаза
        // тренировки): флаг всегда false.
        if resolve_key_action(stage, false, false, &ev.key())
            == Some(AcquaintanceKeyAction::Advance)
        {
            ev.prevent_default();
            advance.run(());
        }
    });

    view! {
        // Контейнер гейтится целиком: в окне финиша внизу слайда не должна
        // висеть пустая полоса с отступом (ревью PR #498).
        <Show when=move || !hand_finishing.get()>
            <div
                class="mt-4 flex items-center justify-between gap-3"
                data-testid="acquaintance-action-bar"
            >
                <Button
                    variant=Signal::derive(|| ButtonVariant::Ghost)
                    on_click=Callback::new(move |_| confirm_open.set(true))
                    test_id=Signal::derive(|| "acquaintance-know-btn".to_string())
                >
                    {t!(i18n, acquaintance.already_know)}
                </Button>

                <Button
                    variant=Signal::derive(|| ButtonVariant::Filled)
                    on_click=Callback::new(move |_| advance.run(()))
                    test_id=Signal::derive(|| "acquaintance-next-btn".to_string())
                >
                    <span>{t!(i18n, lesson.next)}</span>
                    <span class="kbd-hint">
                        {t!(i18n, lesson.space_key)}
                    </span>
                </Button>
            </div>
        </Show>

        <ConfirmModal
            test_id=Signal::derive(|| "acquaintance-know-confirm".to_string())
            is_open=confirm_open
            is_busy=known_in_flight.into()
            title=Signal::derive(move || {
                i18n
                    .get_keys()
                    .acquaintance()
                    .confirm_known()
                    .inner()
                    .to_string()
            })
            message=Signal::derive(move || {
                i18n
                    .get_keys()
                    .acquaintance()
                    .confirm_known_message()
                    .inner()
                    .to_string()
            })
            confirm_label=Signal::derive(move || {
                i18n.get_keys().acquaintance().yes_i_know().inner().to_string()
            })
            on_confirm=on_yes_know
            on_close=Callback::new(move |_| confirm_open.set(false))
        />
    }
}
