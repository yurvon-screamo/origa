//! The banner of a partial startup failure (uwuwu#3080): some
//! dictionaries are missing and a deferred recovery is scheduled or
//! exhausted. Rendered in the routes shell once per app; hidden while a
//! retry shows the loading overlay or the load-error screen is up.

use crate::i18n::{t, use_i18n};
use crate::repository::HybridUserRepository;
use crate::routes::retry_load;
use crate::store::auth_store::AuthStore;
use crate::store::connectivity::ConnectivityStore;
use crate::store::offline_bundle_store::OfflineBundleStore;
use leptos::prelude::*;

use super::{Button, ButtonSize};

/// Whether the recovery banner is on screen: a pending plan, the app
/// itself open (no loading overlay of a retry in flight) and no
/// load-error screen (it carries its own Retry button).
fn recovery_banner_visible(
    recovery_pending: bool,
    all_data_loaded: bool,
    load_failure: bool,
) -> bool {
    recovery_pending && all_data_loaded && !load_failure
}

#[component]
pub fn RecoveryBanner() -> impl IntoView {
    let i18n = use_i18n();
    let auth_store = use_context::<AuthStore>().expect("AuthStore not provided");
    let repository =
        use_context::<HybridUserRepository>().expect("repository context not provided");
    let connectivity = use_context::<ConnectivityStore>().expect("ConnectivityStore not provided");
    let offline_bundle =
        use_context::<OfflineBundleStore>().expect("OfflineBundleStore not provided");

    // Every input is tracked: the banner follows each flag on its own.
    let visible = {
        let auth_store = auth_store.clone();
        Signal::derive(move || {
            recovery_banner_visible(
                auth_store.recovery_pending.get(),
                auth_store.is_all_data_loaded().get(),
                auth_store.load_failure.get(),
            )
        })
    };

    // The retry closure owns its stores: `Show` keeps it behind `Fn`.
    let auth_store_for_retry = auth_store.clone();
    let repository_for_retry = repository.clone();
    let connectivity_for_retry = connectivity.clone();
    let offline_bundle_for_retry = offline_bundle.clone();
    view! {
        <Show when=move || visible.get()>
            <div
                class="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 px-4 pt-2 bg-[var(--warning)] text-[var(--bg-paper)] text-label"
                role="status"
                aria-live="polite"
                data-testid="recovery-banner"
            >
                <span>{t!(i18n, ui.recovery_banner.text)}</span>
                <Button
                    size=ButtonSize::Small
                    test_id="recovery-banner-retry"
                    on_click=Callback::new({
                        let auth_store = auth_store_for_retry.clone();
                        let repository = repository_for_retry.clone();
                        let connectivity = connectivity_for_retry.clone();
                        let offline_bundle = offline_bundle_for_retry.clone();
                        move |_| {
                            retry_load(
                                auth_store.clone(),
                                repository.clone(),
                                connectivity.clone(),
                                offline_bundle.clone(),
                            )
                        }
                    })
                >
                    {t!(i18n, ui.recovery_banner.retry)}
                </Button>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_follows_the_pending_plan() {
        // Pending plan, app open: the banner is on screen.
        assert!(recovery_banner_visible(true, true, false));
        // Everything loaded (a retry succeeded): no banner.
        assert!(!recovery_banner_visible(false, true, false));
        // A retry in flight: the loading overlay is on screen.
        assert!(!recovery_banner_visible(true, false, false));
        // Full failure: the load-error screen carries its own Retry.
        assert!(!recovery_banner_visible(true, true, true));
    }
}
