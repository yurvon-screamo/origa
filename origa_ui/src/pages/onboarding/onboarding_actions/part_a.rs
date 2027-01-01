//! Part of `onboarding_actions.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn create_on_skip_callback<N>(
    repository: crate::repository::HybridUserRepository,
    state: RwSignal<OnboardingState>,
    is_skipping: RwSignal<bool>,
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18nContext<Locale>,
    disposed: StoredValue<()>,
    navigate: N,
) -> Callback<()>
where
    N: Fn(&str, NavigateOptions) + Clone + Send + Sync + 'static,
{
    Callback::new(move |_: ()| {
        let repo = repository.clone();
        let nav = navigate.clone();
        is_skipping.set(true);
        // Snapshot before the spawn: the async chain below must not read
        // page signals after its awaits — the task stays unscoped because
        // the save_sync checkpoint is user intent and has to commit even
        // if the page is disposed mid-save (pattern: save_intro_username).
        let daily_load = state.get_untracked().daily_load;

        spawn_local(async move {
            // get_current_user is a local-only read (IndexedDB); its failure
            // is a storage anomaly no toast advice can fix — log-only by
            // design. The flag reset just re-enables the button.
            // Hard block on remote failure: completing onboarding is a sync
            // checkpoint, so the user must not proceed to /home without a
            // canonical remote record. This differs from the import path
            // below, which logs and continues because the import itself has
            // already committed locally by the time this save runs. The
            // failure is surfaced as an error toast and the button un-sticks
            // so the user can retry with a plain re-click.
            let skipped = SkipOnboardingUseCase::new(&repo)
                .execute(daily_load, loaded_jlpt_content())
                .await;
            // A missing local user record is a storage anomaly no toast
            // advice can fix: log only and re-enable the button.
            // A failed read (`CurrentUserLoad`) is the same log-only
            // anomaly as a missing record: nothing was saved, so no save
            // toast (uwuwu#3102).
            if matches!(
                skipped,
                Err(origa::domain::OrigaError::CurrentUserNotExist
                    | origa::domain::OrigaError::CurrentUserLoad { .. })
            ) {
                tracing::error!("Onboarding skip: get_current_user error");
                if disposed.is_disposed() {
                    return;
                }
                is_skipping.set(false);
                return;
            }
            if let Err(e) = skipped {
                tracing::error!("Onboarding skip: save error: {:?}", e);
                if disposed.is_disposed() {
                    return;
                }
                is_skipping.set(false);
                show_save_error_toast(toasts, i18n);
                return;
            }

            if disposed.is_disposed() {
                return;
            }
            nav("/home", Default::default());
        });
    })
}
pub(crate) fn create_on_start_import_callback(
    repository: crate::repository::HybridUserRepository,
    state: RwSignal<OnboardingState>,
    is_importing: RwSignal<bool>,
    import_progress: RwSignal<Option<ImportProgressEvent>>,
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18nContext<Locale>,
    disposed: StoredValue<()>,
) -> Callback<()> {
    Callback::new(move |_: ()| {
        let repo = repository.clone();
        let cdn = cdn_provider();
        let disposed = disposed;
        is_importing.set(true);
        // Snapshot before the spawn (disposed-signal fix): both branches
        // below used to read `state` after awaits — a page disposed
        // mid-import panicked on the disposed read. The task stays
        // unscoped: the save_sync checkpoints are user intent and must
        // commit regardless of the page's lifetime.
        let daily_load = state.get_untracked().daily_load;
        let target_level = state.get_untracked().target_level();
        // Same snapshot rule: the final sets were read as the task's first
        // statement — a tracked read on the first poll of a detached task
        // panics when the poll lands after the dispose (rule 1, uwuwu#3273).
        let set_ids = state.get_untracked().get_final_sets();

        spawn_local(async move {
            // An empty selection is a valid outcome: the user chose to import
            // nothing. Persist the choices made on the earlier steps (daily
            // load, JLPT progress) through the same sync checkpoint as the
            // skip path, then advance to Scoring — with no imported sets the
            // scoring queue is empty and completes immediately, so onboarding
            // finishes from there. Network-failure branches below surface an
            // error toast (same checkpoint semantics as the skip path); the
            // button un-sticks and the user can retry. The local-only
            // get_current_user branches stay log-only: a storage anomaly has
            // no actionable advice.
            if set_ids.is_empty() {
                // Hard block on remote failure: this save commits the daily
                // load picked on step 2 — proceeding without it would
                // silently drop the user's choice.
                let saved = SaveOnboardingLoadUseCase::new(&repo)
                    .execute(daily_load, loaded_jlpt_content())
                    .await;
                if matches!(
                    saved,
                    Err(origa::domain::OrigaError::CurrentUserNotExist
                        | origa::domain::OrigaError::CurrentUserLoad { .. })
                ) {
                    tracing::error!(
                        "Onboarding empty import: get_current_user failed or no user record"
                    );
                    if disposed.is_disposed() {
                        return;
                    }
                    is_importing.set(false);
                    return;
                }
                if let Err(e) = saved {
                    tracing::error!("Onboarding empty import: save error: {:?}", e);
                    if disposed.is_disposed() {
                        return;
                    }
                    is_importing.set(false);
                    show_save_error_toast(toasts, i18n);
                    return;
                }

                if disposed.is_disposed() {
                    return;
                }
                // Logged after the checkpoint so the message states an
                // outcome, not an intent that an error branch would refute.
                tracing::info!("No sets selected for import — advancing to scoring");
                // An empty selection is a valid summary completion: the
                // user moved on to scoring (issue #774 / ADR-054 §5.1).
                track_step_complete(
                    Summary,
                    locale_code(&i18n.get_locale_untracked()),
                    state.get().selected_level,
                );
                state.update(|s| {
                    s.go_to_next_step();
                });
                is_importing.set(false);
                return;
            }

            // Read the CURRENT profile, not the page-load snapshot: the
            // intro-step name save (and other onboarding writes) land after
            // this page loaded, and the import below persists the FULL
            // record — replaying a stale snapshot would roll those writes
            // back (the lost-display-name bug).
            let Ok(Some(mut user)) = repo.get_current_user().await else {
                tracing::error!("Onboarding import: get_current_user failed or no user record");
                if disposed.is_disposed() {
                    return;
                }
                is_importing.set(false);
                return;
            };

            // Set import tokenizes the word lists (#521): the tokenizer
            // left the startup overlay, so gate on its readiness here. A
            // tokenizer miss means its CDN payload never arrived — same
            // user-facing semantics as a network failure on the import
            // itself, hence the same toast.
            if let Err(e) = crate::loaders::dictionary::ensure_tokenizer_loaded().await {
                tracing::error!("tokenizer unavailable for onboarding import: {e:?}");
                if disposed.is_disposed() {
                    return;
                }
                is_importing.set(false);
                show_save_error_toast(toasts, i18n);
                return;
            }

            // Recalculation runs against the domain JLPT content store
            // (uwuwu#3104, item 12). Applied here so the single save_sync inside execute
            // persists both it and the imported cards together. The daily
            // load is written by the use case itself (uwuwu#3102).
            recalculate_jlpt_progress_if_loaded(&mut user);

            let use_case = ImportOnboardingSetsUseCase::new(&repo, cdn);
            // The hook doubles as the cooperative yield: every progress tick
            // awaits a browser frame, so the indicator renders and the main
            // thread never freezes through the multi-second pipeline
            // (tokenization on WASM blocks cooperatively only between chunks).
            import_progress.set(None);
            let result = use_case
                .execute_with_progress(user, daily_load, set_ids, target_level, |event| {
                    import_progress.set(Some(event));
                    crate::utils::yield_to_browser()
                })
                .await;
            import_progress.set(None);

            if disposed.is_disposed() {
                return;
            }
            match result {
                Ok(import_result) => {
                    tracing::info!(
                        "Imported: {} vocabulary, {} kanji, {} grammar, {} duplicates skipped",
                        import_result.created_vocabulary,
                        import_result.created_kanji,
                        import_result.created_grammar,
                        import_result.skipped_duplicates
                    );

                    // The import checkpoint committed: the user moved on to
                    // scoring (issue #774 / ADR-054 §5.1).
                    track_step_complete(
                        Summary,
                        locale_code(&i18n.get_locale_untracked()),
                        state.get().selected_level,
                    );
                    state.update(|s| {
                        s.go_to_next_step();
                    });
                    is_importing.set(false);
                },
                Err(e) => {
                    tracing::error!("Import failed: {:?}", e);
                    is_importing.set(false);
                    show_save_error_toast(toasts, i18n);
                },
            }
        });
    })
}
