//! The authenticated shell gate: loading, load-failure and consent
//! states before the routed children render.

use leptos::prelude::*;

use crate::loaders::loading_message::{
    LOADING_RESOURCES_TOTAL, LoadingFlags, format_loading_message, loading_message_state,
};
use crate::pages::Login;
use crate::pages::shared::{
    LoadErrorScreen, ResourceDownloadConsent, is_resource_download_consented,
};
use crate::repository::HybridUserRepository;
use crate::store::auth_store::AuthStore;
use crate::store::connectivity::ConnectivityStore;
use crate::store::offline_bundle_store::OfflineBundleStore;
use crate::ui_components::LoadingOverlay;

use super::startup_pipeline::{retry_load, start_dictionary_loading};

#[component]
pub fn ProtectedRoute(children: ChildrenFn) -> impl IntoView {
    let auth_store = expect_context::<AuthStore>();

    let is_authenticated = auth_store.is_authenticated();
    let is_all_data_loaded = auth_store.is_all_data_loaded();
    let is_checking = auth_store.is_checking_session;

    // Guideline 4.2.3(ii) consent gate: the mandatory ~145 MB resource fetch
    // only starts after the user approves it on the consent screen. Both
    // trigger points are gated — this effect (auto-start) and the view branch
    // below (consent screen vs loading overlay).
    let download_consented = RwSignal::new(is_resource_download_consented());

    let repository = expect_context::<HybridUserRepository>();
    let connectivity = expect_context::<ConnectivityStore>();
    let offline_bundle = expect_context::<OfflineBundleStore>();

    Effect::new({
        let auth_store = auth_store.clone();
        let repository = repository.clone();
        let connectivity = connectivity.clone();
        let offline_bundle = offline_bundle.clone();
        move |_| {
            if !download_consented.get() {
                return;
            }
            if !is_checking.get()
                && is_authenticated.get()
                && !is_all_data_loaded.get()
                && !auth_store.is_data_loading_started.get()
            {
                auth_store.is_data_loading_started.set(true);
                start_dictionary_loading(
                    auth_store.clone(),
                    repository.clone(),
                    connectivity.clone(),
                    offline_bundle.clone(),
                );
            }
        }
    });

    move || {
        // Pre-existing login-swallowed-error fix (surfaced by the
        // offline specs): while a login submit is in flight the
        // NOT-authenticated branch must keep <Login/> mounted — routing
        // it through the overlay unmounts the form and its server_error
        // signal, so the failure arrived as a silently collapsed form.
        // The overlay still covers authenticated syncing (onboarding,
        // sync checkpoints) and session checks as before.
        let session_checking_or_authenticated_sync = auth_store.is_checking_session.get()
            || (is_authenticated.get() && auth_store.is_syncing.get());
        if session_checking_or_authenticated_sync {
            let loading_msg: Signal<String> = Signal::derive(move || {
                crate::i18n::use_i18n()
                    .get_keys()
                    .common()
                    .loading()
                    .inner()
                    .to_string()
            });
            view! {
                <LoadingOverlay message=loading_msg />
            }
            .into_any()
        } else if is_authenticated.get() && !is_all_data_loaded.get() && !download_consented.get() {
            let auth_store_for_start = auth_store.clone();
            let repository_for_start = repository.clone();
            let connectivity_for_start = connectivity.clone();
            let offline_bundle_for_start = offline_bundle.clone();
            view! {
                <ResourceDownloadConsent
                    on_start=move |_| {
                        // The consent screen persists the approval (its click
                        // handler) and hands off to the standard loading
                        // overlay. `is_data_loading_started` is set first so
                        // the auto-start effect (reacting to the consent flip)
                        // does not launch a second fetch.
                        auth_store_for_start.is_data_loading_started.set(true);
                        download_consented.set(true);
                        start_dictionary_loading(
                            auth_store_for_start.clone(),
                            repository_for_start.clone(),
                            connectivity_for_start.clone(),
                            offline_bundle_for_start.clone(),
                        );
                    }
                />
            }
            .into_any()
        } else if is_authenticated.get() && auth_store.load_failure.get() {
            // R3-L1: the failure branch outranks the readiness check —
            // after a full failure every readiness flag is also true
            // (tracked flips them on errors), so ordering here decides
            // between the error screen and a hollow "successful" open.
            let auth_store_for_retry = auth_store.clone();
            let repository_for_retry = repository.clone();
            let connectivity_for_retry = connectivity.clone();
            let offline_bundle_for_retry = offline_bundle.clone();
            view! {
                <LoadErrorScreen
                    on_retry=Callback::new(move |_| {
                        retry_load(
                            auth_store_for_retry.clone(),
                            repository_for_retry.clone(),
                            connectivity_for_retry.clone(),
                            offline_bundle_for_retry.clone(),
                        );
                    })
                />
            }
            .into_any()
        } else if is_authenticated.get() && !is_all_data_loaded.get() && download_consented.get() {
            let store = auth_store.clone();
            let loading_msg: Signal<String> = Signal::derive(move || {
                let i18n = crate::i18n::use_i18n();
                let flags = LoadingFlags {
                    vocabulary: store.is_vocabulary_loaded.get(),
                    kanji: store.is_kanji_loaded.get(),
                    grammar: store.is_grammar_loaded.get(),
                    kanji_components: store.is_kanji_components_loaded.get(),
                    phrases: store.is_phrases_loaded.get(),
                    pitch_audio: store.is_pitch_audio_loaded.get(),
                    furigana: store.is_furigana_loaded.get(),
                    jlpt_content: store.is_jlpt_content_loaded.get(),
                };
                let state = loading_message_state(&flags);
                let fetching_template = i18n
                    .get_keys()
                    .ui()
                    .loading_fetching_progress()
                    .inner()
                    .to_string();
                let finalizing_template = i18n
                    .get_keys()
                    .ui()
                    .loading_finalizing_progress()
                    .inner()
                    .to_string();
                format_loading_message(state, &fetching_template, &finalizing_template)
            });
            // Progress bar mirrors the "X of Y" message (Guideline 4.2.3(ii)).
            let progress: Signal<Option<(u32, u32)>> = Signal::derive(move || {
                let completed = [
                    store.is_vocabulary_loaded.get(),
                    store.is_kanji_loaded.get(),
                    store.is_grammar_loaded.get(),
                    store.is_kanji_components_loaded.get(),
                    store.is_phrases_loaded.get(),
                    store.is_pitch_audio_loaded.get(),
                    store.is_furigana_loaded.get(),
                    store.is_jlpt_content_loaded.get(),
                ]
                .into_iter()
                .filter(|loaded| *loaded)
                .count() as u32;
                Some((completed, LOADING_RESOURCES_TOTAL as u32))
            });
            view! {
                <LoadingOverlay
                    message=loading_msg
                    progress
                    test_id="app-loading-overlay"
                />
            }
            .into_any()
        } else if is_authenticated.get() {
            children().into_any()
        } else {
            view! { <Login/> }.into_any()
        }
    }
}
