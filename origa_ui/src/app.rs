use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use tracing::{debug, error, trace};

use crate::core::analytics_identity;
use crate::core::updater;
use crate::feedback::FeedbackContext;

use crate::i18n::{native_language_to_locale, use_i18n};
use crate::pages::login::oauth_listeners::{check_url_oauth_callback, setup_oauth_listener};
use crate::pages::shared::ListUiStore;
use crate::repository::migrate_session_to_store_if_needed;
use crate::routes::AppRoutes;
use crate::store::auth_store::AuthStore;
use crate::store::connectivity::ConnectivityStore;
use crate::store::offline_bundle_store::OfflineBundleStore;
use crate::ui_components::{
    ConnectivityBanner, FeedbackModal, LoadingOverlay, ToastContainer, ToastData, UpdateDrawer,
    hide_boot_splash, inject_font_faces,
};

#[component]
pub fn App() -> impl IntoView {
    inject_font_faces();
    hide_boot_splash();
    let auth_store = AuthStore::new();
    let connectivity = ConnectivityStore::new();
    let offline_bundle_store = OfflineBundleStore::new();
    let toasts: RwSignal<Vec<ToastData>> = RwSignal::new(Vec::new());
    let disposed = StoredValue::new(());

    provide_context(auth_store.repository().clone());
    provide_context(auth_store.clone());
    provide_context(connectivity);
    provide_context(offline_bundle_store);
    // Feedback channel (ADR-055): modal state + Sentry transport.
    provide_context(FeedbackContext::new());
    // Session-scoped card list UI state (filters, pagination, scroll).
    let list_ui_store = ListUiStore::new();
    provide_context(list_ui_store.clone());

    // Session boundary for the list UI state: when authentication ends,
    // every list page returns to defaults. The scroll tracker is guarded by
    // the same flag, so the previous user's position cannot be written back
    // here. Harmless on the very first run (session not yet restored, store
    // is already at defaults; reset is idempotent).
    let is_authenticated = auth_store.is_authenticated();
    Effect::new(move |_| {
        if !is_authenticated.get() {
            list_ui_store.reset();
        }
    });

    let i18n = use_i18n();
    let navigate = use_navigate();

    // AD-1 + AD-4: migrate localStorage → Tauri store (one-time), then check
    // session. Migration MUST complete before check_session reads the store so
    // existing users upgrading from pre-ADR-010 builds keep their session.
    let auth_store_for_session = auth_store.clone();
    // I18nContext is Copy — a plain copy, not a clone (clippy: using_clone_on_copy).
    let i18n_for_session = i18n;
    spawn_local(async move {
        debug!("session lifecycle: starting migration + check_session");
        migrate_session_to_store_if_needed().await;
        auth_store_for_session.check_session(&i18n_for_session);
    });

    // AD-4: OAuth callback checks run concurrently with session check.
    // check_url_oauth_callback handles the web-build URL-fragment path;
    // setup_oauth_listener handles the Tauri deep-link path (both cold-start
    // pending links and live events).
    check_url_oauth_callback(&auth_store, &i18n);
    setup_oauth_listener(auth_store.clone(), i18n);

    // Intercept reload accelerators (Ctrl+R / Cmd+R / F5) so that on Android
    // (physical keyboard) they reload the WebView instead of leaking the
    // tauri.localhost origin to the system browser. No-op in the browser.
    crate::hooks::keyboard_shortcuts::install_reload_guard();
    // Unlock HTMLMediaElement/speechSynthesis autoplay on the first user
    // gesture so lesson-card audio (auto-played from a gesture-less Effect)
    // is not blocked. See hooks::audio_unlock.
    crate::hooks::audio_unlock::install_audio_unlock();

    let update_info = RwSignal::new(None::<updater::UpdateInfo>);
    let download_progress = RwSignal::new(None::<f32>);

    let update_info_clone = update_info;
    spawn_local(async move {
        // Store builds ship without self-update machinery (policy 10.2.5):
        // skip the startup check instead of firing IPC commands that are not
        // registered in that flavor.
        if updater::is_store_build().await {
            tracing::debug!("updater: skipping startup check in store build");
            return;
        }
        if let Some(info) = updater::check_for_updates().await {
            if disposed.is_disposed() {
                return;
            }
            update_info_clone.set(Some(info));
        }
    });

    // Identified analytics after login (uwuwu#3140).
    analytics_identity::install_identity_effect(auth_store.clone(), i18n);

    let i18n_for_lang = i18n;
    Effect::new(move |_| {
        if let Some(user) = auth_store.user.get() {
            let locale = native_language_to_locale(user.native_language());
            tracing::debug!(
                ?locale,
                "App Effect: syncing i18n locale from auth_store.user"
            );
            i18n_for_lang.set_locale(locale);
        }
    });

    // AD-3 + bridge (task origa#3581): SPA navigate Effect — always
    // mounted in App() (unlike the Login page which can unmount). Watches
    // is_authenticated() and decides ONCE per flip (path + stash are read
    // untracked, so deep-link reloads are unaffected):
    // - a stashed absolute backend next → the cross-origin bridge runs
    //   (top-level form POST plants the backend session — the source of
    //   the flip does not matter: email/password, OAuth callback or
    //   check_session of an already signed-in user opening
    //   /login?next=… from a chat bot);
    // - a stashed relative next (/consent, /connections) → navigate
    //   there (plan review finding 6);
    // - no stash on /login → the historical /home navigation (OAuth
    //   path where /login renders outside ProtectedRoute).
    // The email/password path from / does not need navigation: user.set
    // flips ProtectedRoute to Home directly.
    let auth_store_for_nav = auth_store.clone();
    Effect::new(move |_| {
        if auth_store_for_nav.is_authenticated().get() {
            let current_path = web_sys::window()
                .and_then(|w| w.location().pathname().ok())
                .unwrap_or_default();
            let api_base = crate::core::config::backend_api_url();
            let stash = crate::repository::backend_api::peek_external_next();
            match crate::repository::backend_api::login_redirect_decision(
                &current_path,
                true,
                stash.as_deref(),
                &api_base,
            ) {
                crate::repository::backend_api::RedirectDecision::Bridge(raw) => {
                    crate::repository::backend_api::take_external_next();
                    debug!(
                        current_path,
                        "redirect_decision: external next → backend bridge"
                    );
                    crate::repository::backend_api::run_bridge(
                        auth_store_for_nav.bridge_failed,
                        raw,
                    );
                },
                crate::repository::backend_api::RedirectDecision::NavigateTo(relative) => {
                    crate::repository::backend_api::take_external_next();
                    debug!(
                        current_path,
                        relative, "redirect_decision: external relative next → navigate"
                    );
                    navigate(&relative, Default::default());
                },
                crate::repository::backend_api::RedirectDecision::NavigateHome => {
                    debug!(
                        current_path,
                        "redirect_decision: on /login → navigate to /home"
                    );
                    navigate("/home", Default::default());
                },
                crate::repository::backend_api::RedirectDecision::Nothing => {
                    trace!(
                        current_path,
                        "redirect_decision: authenticated but not on /login, no navigate"
                    );
                },
            }
        }
    });

    let on_update = Callback::new(move |_| {
        let disposed = StoredValue::new(());
        spawn_local(async move {
            download_progress.set(Some(0.0));

            let result = updater::download_and_install(move |progress| {
                download_progress.set(Some(progress as f32));
            })
            .await;

            if disposed.is_disposed() {
                return;
            }
            if let Err(e) = result {
                error!("Update failed: {}", e);
                download_progress.set(None);
            }
        });
    });

    let auth_store_for_oauth = auth_store.clone();

    view! {
        <ConnectivityBanner />
        {move || update_info.get().map(|info| view! {
            <UpdateDrawer
                current_version=info.current_version
                new_version=info.version
                on_update=on_update
                download_progress=Signal::from(download_progress)
            />
        })}
        <ToastContainer toasts=toasts duration_ms=5000 />
        <FeedbackModal />
        <Show when=move || auth_store_for_oauth.is_oauth_loading.get()>
            {move || {
                let message = i18n.get_keys().app().logging_in().inner().to_string();
                view! { <LoadingOverlay message=message /> }
            }}
        </Show>
        <AppRoutes />
    }
}
