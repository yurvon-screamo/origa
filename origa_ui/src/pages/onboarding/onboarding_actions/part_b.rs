//! Part of `onboarding_actions.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Persists the display name entered on the intro step when the user moves on.
///
/// Fire-and-forget by design: the name is optional personalization, so a save
/// failure is logged and the user still proceeds (the profile page can fix the
/// name later). An empty input skips the save; an unchanged name skips the
/// write (one read still goes out to compare against the current profile).
///
/// Reads-modifies-writes the *current* profile rather than replaying a
/// snapshot captured at page load: the user can flip the language on this very
/// step, and a stale `native_language`/`daily_load` would silently roll the
/// choice back on the full-record save.
pub(crate) fn create_save_intro_username_callback(
    repository: crate::repository::HybridUserRepository,
    username: RwSignal<String>,
) -> Callback<()> {
    Callback::new(move |_: ()| {
        let name: String = username
            .get_untracked()
            .trim()
            .chars()
            .take(USERNAME_MAX_CHARS)
            .collect();
        if name.is_empty() {
            return;
        }

        let repo = repository.clone();
        spawn_local(async move {
            let Ok(Some(mut user)) = repo.get_current_user().await else {
                tracing::error!("Onboarding intro: get_current_user error");
                return;
            };
            if name == user.username() {
                return;
            }

            user.set_username(name);
            if let Err(e) = repo.save_sync(&user).await {
                tracing::error!("Failed to save username on onboarding intro: {:?}", e);
            }
        });
    })
}
/// Atomically finishes onboarding scoring: clears the per-click "don't know"
/// records, marks the user as onboarding-completed (so `/home` no longer
/// bounces back to `/onboarding`), persists both via a single `save_sync`,
/// then seeds ready-to-learn phrase cards for the now-known vocabulary.
///
/// Phrases are a derivative payload: a failure inside
/// [`CompleteOnboardingScoringUseCase`] before the save_sync bubbles up as
/// `Err`, but a seed-step failure is logged and swallowed so the user can
/// still proceed to `/home`. The next dictionary load will re-run seeding
/// with the up-to-date known-vocabulary hash.
pub(crate) fn create_on_finish_callback<N>(
    repository: crate::repository::HybridUserRepository,
    is_finishing: RwSignal<bool>,
    i18n: I18nContext<Locale>,
    jlpt: Memo<Option<JapaneseLevel>>,
    disposed: StoredValue<()>,
    navigate: N,
) -> Callback<()>
where
    N: Fn(&str, NavigateOptions) + Clone + Send + Sync + 'static,
{
    Callback::new(move |_: ()| {
        // Programmatic `onboarding_complete` at callback entry (attempt
        // parity: this callback navigates home on Ok and Err alike), so
        // the event enters the pending queue instead of racing the
        // navigation as the old declarative button click did
        // (uwuwu#2594 D-class; ADR-054 §5.1).
        track_onboarding_complete(
            locale_code(&i18n.get_locale_untracked()),
            jlpt.get_untracked(),
        );
        let repo = repository.clone();
        let nav = navigate.clone();
        is_finishing.set(true);
        spawn_local(async move {
            let use_case = CompleteOnboardingScoringUseCase::new(&repo);
            match use_case.execute().await {
                Ok(seeded) => {
                    tracing::info!(seeded_phrases = seeded, "Onboarding scoring completed");
                },
                Err(e) => {
                    tracing::warn!(error = ?e, "CompleteOnboardingScoring failed");
                },
            }
            if disposed.is_disposed() {
                return;
            }
            nav("/home", Default::default());
        });
    })
}
