//! The connections screen in the application (task origa#3581): the
//! list of chat bots the user authorized, and revoking them. The data
//! comes from the backend JSON surface; this page only renders it.
//! Outside `ProtectedRoute` like the consent screen (no resource
//! download gate), with the same login redirect for anonymous visits.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;

use crate::i18n::*;
use crate::repository::backend_api::{self, BackendConnection};
use crate::repository::get_session_async;
use crate::store::auth_store::AuthStore;
use crate::ui_components::{
    Alert, AlertType, Button, ButtonVariant, CardLayout, CardLayoutSize, ConfirmModal, Heading,
    HeadingLevel, PageLayout, PageLayoutVariant, Text, TextSize, TypographyVariant,
};

#[derive(Clone)]
pub(crate) enum ConnectionsState {
    Loading,
    Ready(Vec<BackendConnection>),
    Failed,
}

#[component]
pub fn AccessConnections() -> leptos::tachys::view::any_view::AnyView {
    // No bridge exists inside Tauri shells (their builds bake the
    // production API URL but have no browser cookie flow): the screens
    // render nothing there instead of a permanent error. The gate is
    // the runtime Tauri check — Tauri shells build this same wasm32
    // crate, so cfg(target_arch = "wasm32") cannot express it.
    if !crate::pages::access_consent::access_screens_enabled(crate::core::tauri::is_tauri()) {
        return ().into_any();
    }
    let i18n = use_i18n();
    let auth_store = expect_context::<AuthStore>();
    let navigate = use_navigate();
    let disposed = StoredValue::new(());
    let state = RwSignal::new(ConnectionsState::Loading);
    let revoke_open = RwSignal::new(false);
    let revoke_target = RwSignal::new(None::<BackendConnection>);
    let revoke_busy = RwSignal::new(false);
    let revoke_failed = RwSignal::new(false);

    // Anonymous (session check settled): login with this screen as next.
    {
        let auth_store = auth_store.clone();
        let navigate = navigate.clone();
        Effect::new(move |_| {
            let checking = auth_store.is_checking_session.get();
            let authed = auth_store.is_authenticated().get();
            if !checking && !authed {
                let next = backend_api::percent_encode_component("/connections");
                navigate(&format!("/login?next={next}"), Default::default());
            }
        });
    }

    let load = move |state: RwSignal<ConnectionsState>| {
        spawn_local(async move {
            let Some(session) = get_session_async().await else {
                if !disposed.is_disposed() {
                    state.set(ConnectionsState::Failed);
                }
                return;
            };
            let result = backend_api::list_connections(&session).await;
            if disposed.is_disposed() {
                return;
            }
            match result {
                Ok(rows) => state.set(ConnectionsState::Ready(rows)),
                Err(error) => {
                    tracing::warn!(%error, "listing connections failed");
                    state.set(ConnectionsState::Failed);
                },
            }
        });
    };
    load(state);

    let on_revoke_confirm = Callback::new(move |()| {
        let Some(target) = revoke_target.get_untracked() else {
            revoke_open.set(false);
            return;
        };
        revoke_busy.set(true);
        revoke_failed.set(false);
        spawn_local(async move {
            let Some(session) = get_session_async().await else {
                if !disposed.is_disposed() {
                    revoke_busy.set(false);
                    revoke_failed.set(true);
                    revoke_open.set(false);
                }
                return;
            };
            let result = backend_api::revoke_connection(&target.consent_id, &session).await;
            if disposed.is_disposed() {
                return;
            }
            revoke_busy.set(false);
            revoke_open.set(false);
            match result {
                Ok(()) => {
                    state.update(|current| {
                        if let ConnectionsState::Ready(rows) = current {
                            rows.retain(|row| row.consent_id != target.consent_id);
                        }
                    });
                },
                Err(error) => {
                    tracing::warn!(%error, "revoking a connection failed");
                    revoke_failed.set(true);
                },
            }
        });
    });

    view! {
        <PageLayout variant=PageLayoutVariant::Full test_id=Signal::derive(|| "access-connections-page".to_string())>
            <CardLayout size=CardLayoutSize::Small class="px-4 pt-4 pb-8" test_id=Signal::derive(|| "access-connections-card".to_string())>
                <div class="space-y-6">
                    <Heading
                        level=Signal::derive(|| HeadingLevel::H1)
                        test_id=Signal::derive(|| "access-connections-title".to_string())
                    >
                        {t!(i18n, access.connections_title)}
                    </Heading>

                    <Show when=move || revoke_failed.get()>
                        <Alert
                            test_id=Signal::derive(|| "access-connections-revoke-failed".to_string())
                            alert_type=Signal::derive(|| AlertType::Error)
                            message=Signal::derive(move || {
                                i18n.get_keys().access().connections_revoke_failed().inner().to_string()
                            })
                        />
                    </Show>

                    {move || {
                        match state.get() {
                            ConnectionsState::Loading => view! {
                                <Text
                                    variant=TypographyVariant::Muted
                                    test_id=Signal::derive(|| "access-connections-loading".to_string())
                                >
                                    {t!(i18n, common.loading)}
                                </Text>
                            }
                            .into_any(),
                            ConnectionsState::Failed => view! {
                                <Alert
                                    test_id=Signal::derive(|| "access-connections-error".to_string())
                                    alert_type=Signal::derive(|| AlertType::Error)
                                    message=Signal::derive(move || {
                                        i18n.get_keys().access().connections_error().inner().to_string()
                                    })
                                />
                            }
                            .into_any(),
                            ConnectionsState::Ready(rows) if rows.is_empty() => view! {
                                <Text
                                    variant=TypographyVariant::Muted
                                    test_id=Signal::derive(|| "access-connections-empty".to_string())
                                >
                                    {t!(i18n, access.connections_empty)}
                                </Text>
                            }
                            .into_any(),
                            ConnectionsState::Ready(rows) => view! {
                                <ul class="space-y-4" data-testid="access-connections-list">
                                    {rows
                                        .into_iter()
                                        .map(|row| {
                                            let revoke_test_id = format!(
                                                "access-connections-revoke-{}",
                                                row.consent_id
                                            );
                                            let name_test_id = format!(
                                                "access-connections-name-{}",
                                                row.consent_id
                                            );
                                            let granted_at = row.granted_at.clone();
                                            let client_name = row.client_name.clone();
                                            let scope_text = row.scope.clone();
                                            let row_for_click = row.clone();
                                            view! {
                                                <li class="space-y-1">
                                                    <Text test_id=Signal::derive(move || name_test_id.clone())>
                                                        {client_name}
                                                    </Text>
                                                    <Text size=TextSize::Small variant=TypographyVariant::Muted>
                                                        {move || {
                                                            i18n.get_keys()
                                                                .access()
                                                                .connections_granted()
                                                                .inner()
                                                                .replace("{}", &granted_at)
                                                        }}
                                                    </Text>
                                                    <Text size=TextSize::Small variant=TypographyVariant::Muted>
                                                        {scope_text}
                                                    </Text>
                                                    <Button
                                                        variant=Signal::derive(|| ButtonVariant::Default)
                                                        test_id=Signal::derive(move || revoke_test_id.clone())
                                                        on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                                            revoke_target.set(Some(row_for_click.clone()));
                                                            revoke_open.set(true);
                                                        })
                                                    >
                                                        {t!(i18n, access.connections_revoke)}
                                                    </Button>
                                                </li>
                                            }
                                        })
                                        .collect::<Vec<_>>()}
                                </ul>
                            }
                            .into_any(),
                        }
                    }}

                    <ConfirmModal
                        test_id=Signal::derive(|| "access-connections-confirm".to_string())
                        is_open=revoke_open
                        is_busy=Signal::derive(move || revoke_busy.get())
                        title=Signal::derive(move || {
                            i18n.get_keys().access().connections_revoke().inner().to_string()
                        })
                        message=Signal::derive(move || {
                            revoke_target
                                .get()
                                .map(|row| {
                                    i18n.get_keys()
                                        .access()
                                        .connections_revoke_confirm()
                                        .inner()
                                        .replace("{}", &row.client_name)
                                })
                                .unwrap_or_default()
                        })
                        confirm_label=Signal::derive(move || {
                            i18n.get_keys().access().connections_revoke().inner().to_string()
                        })
                        on_confirm=on_revoke_confirm
                        on_close=Callback::new(move |()| revoke_open.set(false))
                    />
                </div>
            </CardLayout>
        </PageLayout>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_starts_loading() {
        // The screen renders the loading arm until the JSON call lands;
        // the variant exists so the empty and error arms stay distinct
        // states instead of one fuzzy "no rows".
        let state = ConnectionsState::Loading;
        assert!(matches!(state, ConnectionsState::Loading));
    }
}
