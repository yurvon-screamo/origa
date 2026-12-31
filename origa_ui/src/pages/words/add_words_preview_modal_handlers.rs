use super::add_words_preview_modal_state::{
    PreviewModalState, apply_create_outcome, format_create_outcome,
};
use crate::i18n::{I18nContext, Locale};
use crate::ui_components::{ToastData, ToastType};
use leptos::ev::MouseEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::Card;
use std::collections::HashSet;
use tracing::error;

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

            spawn_local(async move {
                match state_for_async.create_cards().await {
                    // Честный результат (срез 1, uwuwu#3461): каждое слово
                    // учтено в тосте; окно закрывается только когда ни одно
                    // не провалилось. Провалившиеся остаются отмеченными.
                    Ok(result) => {
                        if disposed.is_disposed() {
                            return;
                        }
                        let created_count = result.created_cards.len();
                        let skipped_count = result.skipped_words.len();
                        let failed_count = result.failed_words.len();
                        let sync_failed = result.sync_error.is_some();
                        let created_bases: HashSet<String> = result
                            .created_cards
                            .iter()
                            .filter_map(|study_card| match study_card.card() {
                                Card::Vocabulary(vocab) => Some(vocab.word().text().to_string()),
                                Card::Counter(counter) => Some(counter.suffix().to_string()),
                                _ => None,
                            })
                            .collect();
                        let failed_bases: HashSet<String> = result
                            .failed_words
                            .iter()
                            .map(|(word, _)| word.clone())
                            .collect();

                        let keys = i18n_for_async.get_keys_untracked();
                        let message = format_create_outcome(
                            keys.words().create_result().inner(),
                            keys.words().not_synced().inner(),
                            created_count,
                            skipped_count,
                            failed_count,
                            sync_failed,
                        );
                        let toast_type = if failed_count > 0 || sync_failed {
                            ToastType::Warning
                        } else {
                            ToastType::Success
                        };
                        let toast_id = toasts_for_async.get().len();
                        toasts_for_async.update(|list| {
                            list.push(ToastData {
                                id: toast_id,
                                toast_type,
                                title: keys.words().create_result_title().inner().to_string(),
                                message,
                                duration_ms: None,
                                closable: true,
                            });
                        });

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
                                &created_bases,
                                &failed_bases,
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
