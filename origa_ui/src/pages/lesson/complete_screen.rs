use super::lesson_state::LessonContext;
use crate::i18n::*;
use crate::repository::set_last_sync_time;
use crate::ui_components::{
    Button, ButtonVariant, Card, DisplayText, Text, TextSize, ToastContainer, ToastData, ToastType,
    TypographyVariant, stop_current_audio,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use leptos_use::use_event_listener;

const SYNC_TOAST_ID: usize = usize::MAX;

/// Lesson-complete sync error branch: a dead session takes the standard
/// session termination path (sync toast removed, AuthStore cleared, the
/// route guard renders Login); every other failure keeps the error toast
/// with the raw error text, as today.
async fn handle_lesson_sync_error(
    toasts: RwSignal<Vec<ToastData>>,
    i18n: crate::i18n::I18nContext<crate::i18n::Locale>,
    auth_store: Option<&crate::store::AuthStore>,
    error: origa::domain::OrigaError,
) {
    if matches!(error, origa::domain::OrigaError::SessionExpired) {
        tracing::warn!(
            stage = "merge",
            error = %error,
            "Lesson complete: sync session expired"
        );
        toasts.update(|t| t.retain(|toast| toast.id != SYNC_TOAST_ID));
        match auth_store {
            Some(auth_store) => auth_store.handle_session_expiry().await,
            None => tracing::warn!(
                "Lesson complete: sync session expired but AuthStore context is unavailable; session not cleared"
            ),
        }
        return;
    }
    toasts.update(|t| t.retain(|toast| toast.id != SYNC_TOAST_ID));
    toasts.update(|t| {
        t.push(ToastData {
            id: t.len(),
            toast_type: ToastType::Error,
            title: i18n
                .get_keys_untracked()
                .lesson()
                .sync_error()
                .inner()
                .to_string(),
            message: error.to_string(),
            duration_ms: Some(5000),
            closable: true,
        });
    });
    tracing::error!("Lesson complete: sync error: {:?}", error);
}

/// Parks the post-lesson user snapshot for the home page: starts the local
/// read in parallel with the navigation so the home stats paint on the
/// first render instead of after a second IndexedDB read (the background
/// merge repaints once it lands). Called from every "leave to home" exit.
fn park_home_handoff(repo: &crate::repository::HybridUserRepository) {
    use origa::traits::UserRepository;

    let repo = repo.clone();
    spawn_local(async move {
        match repo.get_current_user().await {
            Ok(Some(user)) => crate::store::lesson_handoff::store_handoff(user),
            // The home init falls back to its own read; a warn-level trace
            // keeps the missed-instant-paint path diagnosable (its timing
            // is exactly what the handoff exists for).
            Ok(None) => tracing::warn!("Home handoff read found no local user"),
            Err(e) => tracing::warn!("Home handoff read failed: {e:?}"),
        }
    });
}

#[component]
pub fn LessonCompleteScreen(is_completed: RwSignal<bool>, review_count: usize) -> impl IntoView {
    // Session-complete hook: counts the finished session and may trigger
    // the native store review prompt (120-day cooldown, ADR-062). Runs on
    // every mount; the gate keeps it quiet and idempotent.
    crate::core::review_request::maybe_request_app_review(review_count);

    let i18n = use_i18n();
    let navigate = use_navigate();
    let Some(lesson_ctx) = use_context::<LessonContext>() else {
        return ().into_any();
    };
    let Some(is_disposed) = use_context::<StoredValue<()>>() else {
        return ().into_any();
    };
    let is_syncing = RwSignal::new(false);
    let toasts: RwSignal<Vec<ToastData>> = RwSignal::new(Vec::new());
    let auth_store = use_context::<crate::store::AuthStore>();

    // `lesson_finish` carries `locale`, `device`, `platform` and the
    // domain's current level (uwuwu#3140). The level is read before the
    // sync closure takes the store.
    let (lesson_jlpt, lesson_step) = auth_store.as_ref().map_or((None, None), |store| {
        store.user.with(|user| {
            user.as_ref().map_or((None, None), |user| {
                (
                    Some(user.current_japanese_level()),
                    Some(user.current_step()),
                )
            })
        })
    });
    let track_lesson_finish = move || {
        crate::core::analytics_identity::track_user_event(
            "lesson_finish",
            locale_code(&i18n.get_locale_untracked()),
            lesson_jlpt,
            lesson_step,
        );
    };

    let sync_with_server = {
        let lesson_ctx = lesson_ctx.clone();
        move || {
            if is_syncing.get_untracked() {
                return;
            }
            is_syncing.set(true);

            toasts.update(|t| {
                t.push(ToastData {
                    id: SYNC_TOAST_ID,
                    toast_type: ToastType::Info,
                    title: i18n
                        .get_keys_untracked()
                        .lesson()
                        .sync()
                        .inner()
                        .to_string(),
                    message: i18n
                        .get_keys_untracked()
                        .lesson()
                        .saving_progress()
                        .inner()
                        .to_string(),
                    duration_ms: None,
                    closable: false,
                });
            });

            let repo = lesson_ctx.repository.clone();
            let toasts = toasts;
            let auth_store = auth_store.clone();
            // Unscoped on purpose: the merge must complete even if the
            // user leaves the lesson screen while it is in flight. Safe
            // because after its await the task only writes (writes to
            // disposed signals are silent no-ops) and every UI update
            // sits behind the is_disposed guard.
            spawn_local(async move {
                match crate::repository::sync_retry::with_sync_retry(move || {
                    let repo = repo.clone();
                    async move { repo.merge_current_user().await }
                })
                .await
                {
                    Ok(()) => {
                        if is_disposed.is_disposed() {
                            return;
                        }
                        set_last_sync_time(js_sys::Date::now() as u64 / 1000);
                        toasts.update(|t| t.retain(|toast| toast.id != SYNC_TOAST_ID));
                        toasts.update(|t| {
                            t.push(ToastData {
                                id: t.len(),
                                toast_type: ToastType::Success,
                                title: i18n
                                    .get_keys_untracked()
                                    .lesson()
                                    .saved()
                                    .inner()
                                    .to_string(),
                                message: i18n
                                    .get_keys_untracked()
                                    .lesson()
                                    .saved_desc()
                                    .inner()
                                    .to_string(),
                                duration_ms: Some(3000),
                                closable: true,
                            });
                        });
                        tracing::info!("Lesson complete: sync successful");
                    },
                    Err(e) => {
                        if is_disposed.is_disposed() {
                            return;
                        }
                        handle_lesson_sync_error(toasts, i18n, auth_store.as_ref(), e).await;
                    },
                }
                if is_disposed.is_disposed() {
                    return;
                }
                is_syncing.set(false);
            });
        }
    };

    let go_next_lesson = {
        let lesson_ctx = lesson_ctx.clone();
        let sync_with_server = sync_with_server.clone();
        Callback::new(move |_: ()| {
            stop_current_audio();
            sync_with_server();
            lesson_ctx.is_completed.set(false);
            lesson_ctx.reload_trigger.update(|t| *t += 1);
        })
    };

    let go_home = {
        let navigate = navigate.clone();
        let sync_with_server = sync_with_server.clone();
        let handoff_repo = lesson_ctx.repository.clone();
        Callback::new(move |_: ()| {
            stop_current_audio();
            sync_with_server();
            park_home_handoff(&handoff_repo);
            navigate("/home", Default::default());
        })
    };

    let kb_lesson_ctx = lesson_ctx.clone();
    let kb_navigate = navigate;
    let kb_sync = sync_with_server.clone();
    let kb_handoff_repo = lesson_ctx.repository.clone();
    let _ = use_event_listener(document(), leptos::ev::keydown, move |ev| {
        if !is_completed.get() {
            return;
        }

        match ev.key().as_str() {
            "Enter" | " " => {
                if ev.key() == " " {
                    ev.prevent_default();
                }
                stop_current_audio();
                kb_sync();
                kb_lesson_ctx.is_completed.set(false);
                kb_lesson_ctx.reload_trigger.update(|t| *t += 1);
            },
            "Escape" => {
                stop_current_audio();
                kb_sync();
                park_home_handoff(&kb_handoff_repo);
                kb_navigate("/home", Default::default());
            },
            _ => {},
        }
    });

    view! {
        <ToastContainer toasts=toasts duration_ms=5000 />

        <div data-testid="lesson-complete-screen" class="flex-1 flex flex-col justify-center text-center py-8">
            <Card class=Signal::derive(|| "p-6 mb-6 w-full max-w-xl mx-auto".to_string())>
                <div class="grid grid-cols-1 gap-4" data-testid="lesson-complete-stats">
                    <div>
                        <Text size=TextSize::Small variant=TypographyVariant::Muted uppercase=true>
                            {t!(i18n, lesson.passed)}
                        </Text>
                        <DisplayText>
                            {review_count}
                        </DisplayText>
                    </div>
                </div>
            </Card>

            <div class="flex flex-wrap gap-3 justify-center">
                // `lesson_finish` fires programmatively at the button
                // click entry (uwuwu#2594 D-class); the Esc/Space keyboard
                // handler below bypasses these on_click closures, so the
                // ADR-054 §5 keyboard exclusion is unchanged.
                <Button
                    test_id=Signal::derive(|| "lesson-next-btn".to_string())
                    variant=Signal::derive(|| ButtonVariant::Filled)
                    class=Signal::derive(|| "btn-multiline".to_string())
                    on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                        track_lesson_finish();
                        go_next_lesson.run(());
                    })
                >
                    {t!(i18n, lesson.next_lesson)} <span class="kbd-hint">{t!(i18n, lesson.space_key)}</span>
                </Button>

                <Button
                    test_id=Signal::derive(|| "lesson-home-btn".to_string())
                    variant=Signal::derive(|| ButtonVariant::Ghost)
                    class=Signal::derive(|| "btn-multiline".to_string())
                    on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                        track_lesson_finish();
                        go_home.run(());
                    })
                >
                    {t!(i18n, lesson.go_home)} <span class="kbd-hint">"[Esc]"</span>
                </Button>
            </div>
        </div>
    }
    .into_any()
}

#[cfg(all(target_arch = "wasm32", test))]
mod tests {
    use super::*;
    use crate::core::log_capture;
    use crate::store::AuthStore;
    use crate::test_support::{capture_toasts_and_i18n, push_sync_sentinel};
    use leptos::task::tick;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    #[wasm_bindgen_test]
    async fn lesson_helper_expired_session_clears_auth_without_error() {
        // Arrange
        let (_wrapper, toasts, i18n) = capture_toasts_and_i18n();
        push_sync_sentinel(toasts);
        let auth_store = AuthStore::new();
        log_capture::install();
        log_capture::take_events();

        // Act
        handle_lesson_sync_error(
            toasts,
            i18n,
            Some(&auth_store),
            origa::domain::OrigaError::SessionExpired,
        )
        .await;
        tick().await;

        // Assert
        assert!(
            toasts.get_untracked().is_empty(),
            "sync toast removed and no error toast on the session branch, got {} toasts",
            toasts.get_untracked().len()
        );
        assert!(
            !auth_store.is_checking_session.get_untracked(),
            "session handler settles the checking flag so the route guard renders Login"
        );
        assert!(
            auth_store.user.get_untracked().is_none(),
            "session handler clears the user so the route guard renders Login"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .all(|(level, _)| *level != tracing::Level::ERROR),
            "the session branch must not emit an error event: {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|(level, message)| *level == tracing::Level::WARN
                    && message.contains("Lesson complete: sync session expired")),
            "the session branch leaves a warn breadcrumb: {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn lesson_helper_non_session_error_shows_error_toast() {
        // Arrange
        let (_wrapper, toasts, i18n) = capture_toasts_and_i18n();
        push_sync_sentinel(toasts);
        let auth_store = AuthStore::new();
        log_capture::install();
        log_capture::take_events();

        // Act
        handle_lesson_sync_error(
            toasts,
            i18n,
            Some(&auth_store),
            origa::domain::OrigaError::RepositoryError {
                reason: "edge still down".to_string(),
            },
        )
        .await;
        tick().await;

        // Assert
        let list = toasts.get_untracked();
        assert_eq!(list.len(), 1, "exactly the error toast remains");
        assert_eq!(list[0].toast_type, ToastType::Error);
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, _)| *level == tracing::Level::ERROR),
            "a genuine failure stays an error event: {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn lesson_helper_expired_without_auth_store_warns() {
        // Arrange
        let (_wrapper, toasts, i18n) = capture_toasts_and_i18n();
        push_sync_sentinel(toasts);
        log_capture::install();
        log_capture::take_events();

        // Act
        handle_lesson_sync_error(
            toasts,
            i18n,
            None,
            origa::domain::OrigaError::SessionExpired,
        )
        .await;
        tick().await;

        // Assert
        assert!(
            toasts.get_untracked().is_empty(),
            "sync toast removed even without an AuthStore"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, message)| *level == tracing::Level::WARN
                    && message.contains("AuthStore context is unavailable")),
            "a missing AuthStore on the session branch must be visible: {events:?}"
        );
        assert!(
            events
                .iter()
                .all(|(level, _)| *level != tracing::Level::ERROR),
            "the session branch must not emit an error event: {events:?}"
        );
    }
}
