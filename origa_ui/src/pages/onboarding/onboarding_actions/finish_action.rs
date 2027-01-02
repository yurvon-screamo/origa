//! Scoring finish: atomic completion checkpoint, then navigate home
//! on both outcomes (attempt parity for the telemetry event).

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_i18n::I18nContext;
use leptos_router::NavigateOptions;
use origa::domain::JapaneseLevel;
use origa::use_cases::CompleteOnboardingScoringUseCase;

use super::super::telemetry::track_onboarding_complete;
use crate::i18n::{Locale, locale_code};

pub(in super::super) fn create_on_finish_callback<N>(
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
