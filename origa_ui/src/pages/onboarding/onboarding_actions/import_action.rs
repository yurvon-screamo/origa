//! Start-import action: persist the onboarding choices, then import
//! the selected sets with progress. Snapshot-first: the async chain
//! never reads page signals after its awaits except through the
//! disposed-guarded reads the original inline form made.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_i18n::I18nContext;
use origa::domain::recalculate_jlpt_progress_if_loaded;
use origa::traits::UserRepository;
use origa::use_cases::{
    ImportOnboardingSetsUseCase, ImportProgressEvent, SaveOnboardingLoadUseCase,
};

use super::super::onboarding_state::OnboardingState;
use super::super::onboarding_state::OnboardingStep::Summary;
use super::super::telemetry::track_step_complete;
use super::save_error_toast::show_save_error_toast;
use crate::i18n::{Locale, locale_code};
use crate::loaders::loaded_jlpt_content;
use crate::repository::cdn_provider::{self, CacheFirstCdnProvider};
use crate::ui_components::ToastData;

type I18n = I18nContext<Locale>;

/// Empty-selection outcome: persist the choices through the same sync
/// checkpoint as the skip path, then advance to Scoring. Returns
/// false when this load stops here (error branch or disposed).
#[allow(clippy::too_many_arguments)]
async fn save_empty_selection(
    repo: &crate::repository::HybridUserRepository,
    daily_load: origa::domain::DailyLoad,
    state: RwSignal<OnboardingState>,
    is_importing: RwSignal<bool>,
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18n,
    disposed: StoredValue<()>,
) -> bool {
    // Hard block on remote failure: this save commits the daily
    // load picked on step 2 — proceeding without it would
    // silently drop the user's choice.
    let saved = SaveOnboardingLoadUseCase::new(repo)
        .execute(daily_load, loaded_jlpt_content())
        .await;
    if matches!(
        saved,
        Err(origa::domain::OrigaError::CurrentUserNotExist
            | origa::domain::OrigaError::CurrentUserLoad { .. })
    ) {
        tracing::error!("Onboarding empty import: get_current_user failed or no user record");
        if disposed.is_disposed() {
            return false;
        }
        is_importing.set(false);
        return false;
    }
    if let Err(e) = saved {
        tracing::error!("Onboarding empty import: save error: {:?}", e);
        if disposed.is_disposed() {
            return false;
        }
        is_importing.set(false);
        show_save_error_toast(toasts, i18n);
        return false;
    }

    if disposed.is_disposed() {
        return false;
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
    true
}

/// Tokenizer gate for the set import: tokenization of the word lists
/// (#521) left the startup overlay, so readiness is checked here. A
/// miss carries the same user-facing semantics as a network failure
/// on the import itself, hence the same toast.
async fn ensure_tokenizer_for_import(
    is_importing: RwSignal<bool>,
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18n,
    disposed: StoredValue<()>,
) -> bool {
    if let Err(e) = crate::loaders::dictionary::ensure_tokenizer_loaded().await {
        tracing::error!("tokenizer unavailable for onboarding import: {e:?}");
        if disposed.is_disposed() {
            return false;
        }
        is_importing.set(false);
        show_save_error_toast(toasts, i18n);
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
async fn run_import_flow(
    repo: crate::repository::HybridUserRepository,
    cdn: &'static CacheFirstCdnProvider,
    state: RwSignal<OnboardingState>,
    is_importing: RwSignal<bool>,
    import_progress: RwSignal<Option<ImportProgressEvent>>,
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18n,
    disposed: StoredValue<()>,
    daily_load: origa::domain::DailyLoad,
    target_level: origa::domain::JapaneseLevel,
    set_ids: Vec<String>,
) {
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
        let _ = save_empty_selection(
            &repo,
            daily_load,
            state,
            is_importing,
            toasts,
            i18n,
            disposed,
        )
        .await;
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

    if !ensure_tokenizer_for_import(is_importing, toasts, i18n, disposed).await {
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
}

pub(in super::super) fn create_on_start_import_callback(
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
        let cdn = cdn_provider::cdn();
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

        spawn_local(run_import_flow(
            repo,
            cdn,
            state,
            is_importing,
            import_progress,
            toasts,
            i18n,
            disposed,
            daily_load,
            target_level,
            set_ids,
        ));
    })
}
