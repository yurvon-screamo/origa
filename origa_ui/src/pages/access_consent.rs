//! The OAuth consent screen in the application's own design (task
//! origa#3581): the backend redirects here from `/authorize`; the
//! answer goes back as one JSON call and the browser navigates to the
//! backend authorize URL, which mints the code (or the denial). The
//! route sits OUTSIDE `ProtectedRoute` on purpose: connecting a chat
//! bot must not pull the ~145 MB resource bundle first.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;

use crate::i18n::*;
use crate::repository::backend_api;
use crate::repository::get_session_async;
use crate::store::auth_store::AuthStore;
use crate::ui_components::{
    Alert, AlertType, Button, ButtonVariant, CardLayout, CardLayoutSize, Heading, HeadingLevel,
    PageLayout, PageLayoutVariant, Text, TextSize, TypographyVariant,
};

/// Whether the bridge screens exist in this shell: only web builds
/// have the browser cookie bridge (Tauri shells build the same wasm32
/// crate, so the gate is this runtime check, pinned by unit tests).
pub fn access_screens_enabled(is_tauri: bool) -> bool {
    !is_tauri
}

/// The backend URL the browser lands on after the answer was recorded:
/// `{api}{return_to}` for a validated relative authorize path.
pub fn consent_target(return_to: &str, api_base: &str) -> Option<String> {
    backend_api::is_authorize_return_to(return_to)
        .then(|| format!("{}{}", api_base.trim_end_matches('/'), return_to))
}

/// The decision words of the JSON contract, per button.
pub fn consent_decision_word(deny: bool, remember: bool) -> &'static str {
    if deny {
        "deny"
    } else if remember {
        "remember"
    } else {
        "once"
    }
}

/// Reads the consent query parameters from the current URL (empty on
/// non-wasm targets).
fn query_params() -> (String, String, String, String) {
    #[cfg(target_arch = "wasm32")]
    {
        let search = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .unwrap_or_default();
        let get = |name: &str| backend_api::query_param(&search, name).unwrap_or_default();
        let client_id = get("client_id");
        let client_name = get("client_name");
        let client_name = if client_name.is_empty() {
            client_id.clone()
        } else {
            client_name
        };
        (client_id, client_name, get("scope"), get("return_to"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        (String::new(), String::new(), String::new(), String::new())
    }
}

/// The current path + query, for the login `next` round trip.
fn current_relative_url() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let path = web_sys::window()
            .and_then(|w| w.location().pathname().ok())
            .unwrap_or_else(|| "/consent".to_string());
        let search = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .unwrap_or_default();
        format!("{path}{search}")
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        "/consent".to_string()
    }
}

#[component]
pub fn AccessConsent() -> leptos::tachys::view::any_view::AnyView {
    // No bridge exists inside Tauri shells (their builds bake the
    // production API URL but have no browser cookie flow): the screens
    // render nothing there instead of a permanent error. The gate is
    // the runtime Tauri check — Tauri shells build this same wasm32
    // crate, so cfg(target_arch = "wasm32") cannot express it.
    if !access_screens_enabled(crate::core::tauri::is_tauri()) {
        return ().into_any();
    }
    let i18n = use_i18n();
    let auth_store = expect_context::<AuthStore>();
    let navigate = use_navigate();
    let disposed = StoredValue::new(());

    let (client_id, client_name, scope, return_to) = query_params();
    let bad_params =
        RwSignal::new(client_id.is_empty() || !backend_api::is_authorize_return_to(&return_to));
    let busy = RwSignal::new(false);
    let failed = RwSignal::new(false);

    // No UI session: the login page with this screen as relative next.
    {
        let auth_store = auth_store.clone();
        let navigate = navigate.clone();
        Effect::new(move |_| {
            let checking = auth_store.is_checking_session.get();
            let authed = auth_store.is_authenticated().get();
            if !checking && !authed {
                let next = backend_api::percent_encode_component(&current_relative_url());
                navigate(&format!("/login?next={next}"), Default::default());
            }
        });
    }

    let scope_labels: Vec<String> = scope
        .split_whitespace()
        .map(|token| scope_label(&i18n, token))
        .collect();

    let submit = build_submit(
        client_id.clone(),
        scope.clone(),
        return_to.clone(),
        busy,
        failed,
        disposed,
    );

    let consent_body = {
        let submit_deny = submit;
        let submit_once = submit;
        let submit_remember = submit;
        move || {
            if bad_params.get() {
                view! {
                    <Alert
                        test_id=Signal::derive(|| "access-consent-error".to_string())
                        alert_type=Signal::derive(|| AlertType::Error)
                        message=Signal::derive(move || {
                            i18n.get_keys().access().consent_bad_params().inner().to_string()
                        })
                    />
                }
                .into_any()
            } else {
                let client_name = client_name.clone();
                let scope_labels = scope_labels.clone();
                view! {
                    <div class="space-y-4">
                        <Text test_id=Signal::derive(|| "access-consent-client".to_string())>
                            {move || {
                                i18n.get_keys()
                                    .access()
                                    .consent_intro()
                                    .inner()
                                    .replace("{}", &client_name)
                            }}
                        </Text>
                        <ul class="list-disc pl-5 space-y-1" data-testid="access-consent-scopes">
                            {scope_labels
                                .into_iter()
                                .map(|label| {
                                    view! {
                                        <li>
                                            <Text size=TextSize::Small>{label}</Text>
                                        </li>
                                    }
                                })
                                .collect::<Vec<_>>()}
                        </ul>

                        <Show when=move || failed.get()>
                            <Alert
                                test_id=Signal::derive(|| "access-consent-failed".to_string())
                                alert_type=Signal::derive(|| AlertType::Error)
                                message=Signal::derive(move || {
                                    i18n.get_keys().access().consent_failed().inner().to_string()
                                })
                            />
                        </Show>

                        <div class="flex flex-col gap-3">
                            <Button
                                variant=Signal::derive(|| ButtonVariant::Default)
                                disabled=busy
                                test_id=Signal::derive(|| "access-consent-deny".to_string())
                                class=Signal::derive(|| "w-full".to_string())
                                on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                    submit_deny.run(consent_decision_word(true, false));
                                })
                            >
                                {t!(i18n, access.consent_deny)}
                            </Button>
                            <Button
                                variant=Signal::derive(|| ButtonVariant::Filled)
                                disabled=busy
                                test_id=Signal::derive(|| "access-consent-once".to_string())
                                class=Signal::derive(|| "w-full".to_string())
                                on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                    submit_once.run(consent_decision_word(false, false));
                                })
                            >
                                {t!(i18n, access.consent_once)}
                            </Button>
                            <Button
                                variant=Signal::derive(|| ButtonVariant::Olive)
                                disabled=busy
                                test_id=Signal::derive(|| "access-consent-remember".to_string())
                                class=Signal::derive(|| "w-full".to_string())
                                on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                    submit_remember.run(consent_decision_word(false, true));
                                })
                            >
                                {t!(i18n, access.consent_remember)}
                            </Button>
                        </div>
                        <Text size=TextSize::Small variant=TypographyVariant::Muted>
                            {t!(i18n, access.consent_remember_hint)}
                        </Text>
                    </div>
                }
                .into_any()
            }
        }
    };

    view! {
        <PageLayout variant=PageLayoutVariant::Full test_id=Signal::derive(|| "access-consent-page".to_string())>
            <CardLayout size=CardLayoutSize::Small class="px-4 pt-4 pb-8" test_id=Signal::derive(|| "access-consent-card".to_string())>
                <div class="space-y-6">
                    <Heading
                        level=Signal::derive(|| HeadingLevel::H1)
                        test_id=Signal::derive(|| "access-consent-title".to_string())
                    >
                        {t!(i18n, access.consent_title)}
                    </Heading>

                    {consent_body()}
                </div>
            </CardLayout>
        </PageLayout>
    }
    .into_any()
}

/// Builds the consent-answer callback: records the decision on the
/// backend, then navigates the browser to the authorize URL. Reads of
/// the component signals after each await sit behind the disposed
/// guard (the login page's pattern).
fn build_submit(
    client_id: String,
    scope: String,
    return_to: String,
    busy: RwSignal<bool>,
    failed: RwSignal<bool>,
    disposed: StoredValue<()>,
) -> Callback<&'static str> {
    Callback::new(move |decision_word: &'static str| {
        busy.set(true);
        failed.set(false);
        let client_id = client_id.clone();
        let scope = scope.clone();
        let target = consent_target(&return_to, &crate::core::config::backend_api_url());
        spawn_local(async move {
            let Some(session) = get_session_async().await else {
                if !disposed.is_disposed() {
                    busy.set(false);
                    failed.set(true);
                }
                return;
            };
            let result =
                backend_api::submit_consent(decision_word, &client_id, &scope, &session).await;
            if disposed.is_disposed() {
                return;
            }
            match result {
                Ok(()) => {
                    let has_target = target.is_some();
                    #[cfg(target_arch = "wasm32")]
                    if let Some(target) = target {
                        if let Some(window) = web_sys::window() {
                            let _ = window.location().set_href(&target);
                        }
                    }
                    if !has_target {
                        busy.set(false);
                        failed.set(true);
                    }
                },
                Err(error) => {
                    tracing::warn!(%error, "consent submit failed");
                    busy.set(false);
                    failed.set(true);
                },
            }
        });
    })
}

/// Human wording for one scope token; an unknown scope shows its raw
/// name (the same fallback the deleted backend page used).
fn scope_label(i18n: &I18nContext<Locale>, token: &str) -> String {
    let keys = i18n.get_keys().access();
    let text = match token {
        "read" => keys.scope_read().inner().to_string(),
        "review" => keys.scope_review().inner().to_string(),
        "write" => keys.scope_write().inner().to_string(),
        _ => return token.to_string(),
    };
    if text.is_empty() {
        token.to_string()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_is_only_a_backend_authorize_url() {
        assert_eq!(
            consent_target("/authorize?x=1", "https://api.origa.jp"),
            Some("https://api.origa.jp/authorize?x=1".to_string())
        );
        assert_eq!(consent_target("/consent", "https://api.origa.jp"), None);
        assert_eq!(
            consent_target("//evil.example.org/authorize", "https://api.origa.jp"),
            None
        );
    }

    #[test]
    fn access_screens_exist_only_outside_tauri_shells() {
        assert!(access_screens_enabled(false), "web build: screens on");
        assert!(!access_screens_enabled(true), "Tauri shell: screens off");
    }

    #[test]
    fn decision_words_match_the_backend_contract() {
        assert_eq!(consent_decision_word(true, true), "deny");
        assert_eq!(consent_decision_word(false, true), "remember");
        assert_eq!(consent_decision_word(false, false), "once");
    }
}
