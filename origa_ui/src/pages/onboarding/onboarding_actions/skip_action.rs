//! Skip onboarding: the remote save is a hard checkpoint — a remote
//! failure toasts and un-sticks the button instead of proceeding.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_i18n::I18nContext;
use leptos_router::NavigateOptions;
use origa::use_cases::SkipOnboardingUseCase;

use super::super::onboarding_state::OnboardingState;
use super::save_error_toast::show_save_error_toast;
use crate::i18n::Locale;
use crate::loaders::loaded_jlpt_content;
use crate::ui_components::ToastData;

pub(in super::super) fn create_on_skip_callback<N>(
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
