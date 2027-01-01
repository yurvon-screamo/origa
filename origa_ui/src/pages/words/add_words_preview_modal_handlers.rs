use super::add_words_preview_modal_state::{
    PreviewModalState, apply_create_outcome, create_outcome,
};
use crate::i18n::{I18nContext, Locale};
use crate::ui_components::ToastData;
use leptos::ev::MouseEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::sync::atomic::{AtomicUsize, Ordering};
use tracing::error;

static CREATE_TOAST_SEQ: AtomicUsize = AtomicUsize::new(0);

pub struct PreviewModalHandlers {
    pub on_analyze: Callback<()>,
    pub on_word_toggle: Callback<String>,
    pub on_create: Callback<()>,
    pub on_cancel: Callback<MouseEvent>,
}

pub fn create_preview_modal_handlers(
    state: PreviewModalState,
    is_open: RwSignal<bool>,
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18nContext<Locale>,
) -> PreviewModalHandlers {
    let on_analyze = {
        let state = state.clone();
        Callback::new(move |_| {
            state.analyze_text();
        })
    };

    let on_word_toggle = {
        let state = state.clone();
        Callback::new(move |word| {
            state.toggle_word(word);
        })
    };

    let on_create = {
        let state = state.clone();
        let disposed = state.disposed;
        Callback::new(move |_| {
            let selected_words_count = state.selected_words.get_untracked().len();
            if selected_words_count == 0 {
                return;
            }

            let is_creating = state.is_creating;
            let error = state.error_message;
            let state_for_async = state.clone();
            let is_open_for_async = is_open;
            let toasts_for_async = toasts;
            let i18n_for_async = i18n;

            is_creating.set(true);
            error.set(None);

            // The future is created here, while the owner is alive: its
            // inputs are read at creation, and the first poll of a spawned
            // task may land after the page was disposed (P1: dispose after
            // the list refresh, uwuwu#3461).
            let creation = state_for_async.create_cards();
            spawn_local(async move {
                match creation.await {
                    // Честный результат (срез 1, uwuwu#3461): каждое слово
                    // учтено в тосте; окно закрывается только когда ни одно
                    // не провалилось. Провалившиеся остаются отмеченными.
                    Ok(result) => {
                        if disposed.is_disposed() {
                            return;
                        }
                        // Правила итога живут в state (`create_outcome`,
                        // `apply_create_outcome`), здесь только их применение.
                        let outcome = create_outcome(
                            &result,
                            i18n_for_async,
                            CREATE_TOAST_SEQ.fetch_add(1, Ordering::Relaxed),
                        );
                        let failed_count = result.failed_words.len();
                        let created_count = result.created_cards.len();
                        toasts_for_async.update(|list| list.push(outcome.toast));

                        is_creating.set(false);
                        if created_count > 0 {
                            state_for_async.refresh_trigger.update(|v| *v += 1);
                        }
                        if failed_count == 0 {
                            state_for_async.reset();
                            is_open_for_async.set(false);
                        } else {
                            let (words, selected) = apply_create_outcome(
                                &state_for_async.analyzed_words.get_untracked(),
                                &state_for_async.selected_words.get_untracked(),
                                &outcome.created_bases,
                                &outcome.failed_bases,
                            );
                            state_for_async.analyzed_words.set(words);
                            state_for_async.selected_words.set(selected);
                        }
                    },
                    Err(e) => {
                        error!(error = %e, "OCR preview word creation failed");
                        if disposed.is_disposed() {
                            return;
                        }
                        is_creating.set(false);
                        error.set(Some(e.to_string()));
                    },
                }
            });
        })
    };

    let on_cancel = {
        Callback::new(move |_| {
            state.reset();
            is_open.set(false);
        })
    };

    PreviewModalHandlers {
        on_analyze,
        on_word_toggle,
        on_create,
        on_cancel,
    }
}
