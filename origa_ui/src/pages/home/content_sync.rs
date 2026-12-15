use crate::i18n::Locale;
use crate::repository::HybridUserRepository;
use crate::store::AuthStore;
use crate::ui_components::{ToastData, ToastType};
use leptos::prelude::*;
use leptos_i18n::I18nContext;
use origa::domain::{OrigaError, User};
use origa::traits::UserRepository;
use std::future::Future;
use std::sync::Arc;

const SYNC_TOAST_ID: usize = usize::MAX;

pub fn show_sync_toast(toasts: RwSignal<Vec<ToastData>>, i18n: I18nContext<Locale>) {
    let title = i18n.get_keys_untracked().home().sync().inner().to_string();
    let message = i18n
        .get_keys_untracked()
        .home()
        .sync_data()
        .inner()
        .to_string();
    toasts.update(|t| {
        t.push(ToastData {
            id: SYNC_TOAST_ID,
            toast_type: ToastType::Info,
            title,
            message,
            duration_ms: None,
            closable: false,
        });
    });
}

pub fn show_sync_success_toast(toasts: RwSignal<Vec<ToastData>>, i18n: I18nContext<Locale>) {
    let title = i18n.get_keys_untracked().home().sync().inner().to_string();
    let message = i18n
        .get_keys_untracked()
        .home()
        .sync_success()
        .inner()
        .to_string();
    toasts.update(|t| t.retain(|toast| toast.id != SYNC_TOAST_ID));
    toasts.update(|t| {
        t.push(ToastData {
            id: t.len(),
            toast_type: ToastType::Success,
            title,
            message,
            duration_ms: None,
            closable: true,
        });
    });
}

pub fn show_sync_error_toast(
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18nContext<Locale>,
    error: &OrigaError,
) {
    tracing::error!(error = %error, "User data sync failed");
    let title = i18n
        .get_keys_untracked()
        .home()
        .sync_error()
        .inner()
        .to_string();
    // The raw error goes to the log (and on to Sentry through the
    // console-error capture integration); the user sees a readable
    // message instead of an OrigaError dump.
    let message = i18n
        .get_keys_untracked()
        .home()
        .sync_error_message()
        .inner()
        .to_string();
    toasts.update(|t| {
        t.retain(|toast| toast.id != SYNC_TOAST_ID);
        t.push(ToastData {
            id: t.len(),
            toast_type: ToastType::Error,
            title,
            message,
            duration_ms: None,
            closable: true,
        });
    });
}

pub async fn run_sync(repo: HybridUserRepository) -> Result<Option<User>, OrigaError> {
    let merge_repo = repo.clone();
    run_sync_core_with_delay(
        crate::repository::sync_retry::SYNC_RETRY_DELAY_MS as u32,
        Arc::new(move || {
            let repo = merge_repo.clone();
            async move { repo.merge_current_user().await }
        }),
        Arc::new(move || {
            let repo = repo.clone();
            async move { repo.get_current_user().await }
        }),
    )
    .await
}

/// The sync core, generic over the merge/fetch operations so the failure
/// classification runs against injected closures in tests (the
/// `save_sync_core_with_delay` pattern). `delay_ms` is the retry backoff,
/// injectable so tests never wait out the production delay.
async fn run_sync_core_with_delay<M, MFut, F, FFut>(
    delay_ms: u32,
    merge: Arc<M>,
    fetch: Arc<F>,
) -> Result<Option<User>, OrigaError>
where
    M: Fn() -> MFut,
    MFut: Future<Output = Result<(), OrigaError>>,
    F: Fn() -> FFut,
    FFut: Future<Output = Result<Option<User>, OrigaError>>,
{
    // One-shot retry: the Railway edge intermittently answers
    // "upstream error" without reaching the container (usually around
    // redeploys); a second attempt lands after the hiccup.
    crate::repository::sync_retry::with_sync_retry_delay(delay_ms, move || {
        let merge = Arc::clone(&merge);
        let fetch = Arc::clone(&fetch);
        async move {
            merge()
                .await
                .inspect_err(|e| log_sync_failure("merge", e))?;
            fetch()
                .await
                .inspect_err(|e| log_sync_failure("post_sync_fetch", e))
        }
    })
    .await
}

/// Logs one sync stage failure classified by substance: an expired
/// session is the expected terminal state (the caller terminates it
/// through the standard session path), so it stays a warn breadcrumb —
/// an error here reaches Sentry as a sync-breakage event. Every other
/// failure is a genuine sync breakage and keeps the error level.
fn log_sync_failure(stage: &'static str, error: &OrigaError) {
    if matches!(error, OrigaError::SessionExpired) {
        tracing::warn!(stage, error = %error, "User data sync failed");
    } else {
        tracing::error!(stage, error = %error, "User data sync failed");
    }
}

/// Home sync error branch: a dead session takes the standard session
/// termination path (sync toast removed, AuthStore cleared, ProtectedRoute
/// renders Login); every other failure keeps the error toast. The error
/// toast helper itself logs at error level, so it must never run on the
/// session branch.
pub(crate) async fn handle_home_sync_error(
    toasts: RwSignal<Vec<ToastData>>,
    i18n: I18nContext<Locale>,
    auth_store: Option<&AuthStore>,
    error: OrigaError,
) {
    if matches!(error, OrigaError::SessionExpired) {
        toasts.update(|t| t.retain(|toast| toast.id != SYNC_TOAST_ID));
        match auth_store {
            Some(auth_store) => auth_store.handle_session_expiry().await,
            None => tracing::warn!(
                "Home sync session expired but AuthStore context is unavailable; session not cleared"
            ),
        }
        return;
    }
    show_sync_error_toast(toasts, i18n, &error);
}

#[cfg(all(target_arch = "wasm32", test))]
mod tests {
    use super::*;
    use crate::core::log_capture;
    use crate::test_support::{capture_toasts_and_i18n, push_sync_sentinel};
    use leptos::task::tick;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    #[wasm_bindgen_test]
    async fn session_expired_merge_is_warn_not_error() {
        // Arrange
        log_capture::install();
        log_capture::take_events();
        let merge = Arc::new(|| async { Err(OrigaError::SessionExpired) });
        let fetch = Arc::new(|| async { Ok(None) });

        // Act
        let result = run_sync_core_with_delay(0, merge, fetch).await;

        // Assert
        assert!(
            matches!(result, Err(OrigaError::SessionExpired)),
            "the classified outcome stays Err(SessionExpired), got: {result:?}"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, message)| *level == tracing::Level::WARN
                    && message.contains("User data sync failed")),
            "an expired session is a breadcrumb, got: {events:?}"
        );
        assert!(
            events
                .iter()
                .all(|(level, _)| *level != tracing::Level::ERROR),
            "an expired session must not reach Sentry as an error event: {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn session_expired_fetch_is_warn_not_error() {
        // Arrange
        log_capture::install();
        log_capture::take_events();
        let merge = Arc::new(|| async { Ok(()) });
        let fetch = Arc::new(|| async { Err(OrigaError::SessionExpired) });

        // Act
        let result = run_sync_core_with_delay(0, merge, fetch).await;

        // Assert
        assert!(
            matches!(result, Err(OrigaError::SessionExpired)),
            "the fetch-stage classified outcome stays Err(SessionExpired), got: {result:?}"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, message)| *level == tracing::Level::WARN
                    && message.contains("User data sync failed")),
            "an expired session on the fetch stage is a breadcrumb, got: {events:?}"
        );
        assert!(
            events
                .iter()
                .all(|(level, _)| *level != tracing::Level::ERROR),
            "an expired session on the fetch stage must not reach Sentry as an error event: {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn session_expired_merge_is_never_retried() {
        // Arrange
        use std::sync::atomic::{AtomicUsize, Ordering};
        log_capture::install();
        log_capture::take_events();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let merge = Arc::new(move || {
            let counter = Arc::clone(&counter);
            async move {
                counter.fetch_add(1, Ordering::SeqCst);
                Err(OrigaError::SessionExpired)
            }
        });
        let fetch = Arc::new(|| async { Ok(None) });

        // Act
        let result = run_sync_core_with_delay(0, merge, fetch).await;

        // Assert
        assert!(
            matches!(result, Err(OrigaError::SessionExpired)),
            "the classified outcome stays Err(SessionExpired), got: {result:?}"
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "an expired session needs a re-login, not a second roundtrip"
        );
    }

    #[wasm_bindgen_test]
    async fn non_session_merge_error_stays_error() {
        // Arrange
        log_capture::install();
        log_capture::take_events();
        let merge = Arc::new(|| async {
            Err(OrigaError::RepositoryError {
                reason: "edge still down".to_string(),
            })
        });
        let fetch = Arc::new(|| async { Ok(None) });

        // Act
        let result = run_sync_core_with_delay(0, merge, fetch).await;

        // Assert
        assert!(result.is_err(), "a genuine sync failure must surface");
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, message)| *level == tracing::Level::ERROR
                    && message.contains("User data sync failed")),
            "a genuine sync failure stays an error, got: {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn home_helper_expired_session_clears_auth_without_error() {
        // Arrange
        let (_wrapper, toasts, i18n) = capture_toasts_and_i18n();
        push_sync_sentinel(toasts);
        let auth_store = AuthStore::new();
        log_capture::install();
        log_capture::take_events();

        // Act
        handle_home_sync_error(toasts, i18n, Some(&auth_store), OrigaError::SessionExpired).await;
        tick().await;

        // Assert
        assert!(
            toasts.get_untracked().is_empty(),
            "sync toast removed and no error toast on the session branch, got {} toasts",
            toasts.get_untracked().len()
        );
        assert!(
            !auth_store.is_checking_session.get_untracked(),
            "session handler settles the checking flag so ProtectedRoute renders Login"
        );
        assert!(
            auth_store.user.get_untracked().is_none(),
            "session handler clears the user so ProtectedRoute renders Login"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .all(|(level, _)| *level != tracing::Level::ERROR),
            "the session branch must not emit an error event: {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn home_helper_non_session_error_shows_error_toast() {
        // Arrange
        let (_wrapper, toasts, i18n) = capture_toasts_and_i18n();
        push_sync_sentinel(toasts);
        let auth_store = AuthStore::new();
        log_capture::install();
        log_capture::take_events();

        // Act
        handle_home_sync_error(
            toasts,
            i18n,
            Some(&auth_store),
            OrigaError::RepositoryError {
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
    async fn home_helper_expired_without_auth_store_warns() {
        // Arrange
        let (_wrapper, toasts, i18n) = capture_toasts_and_i18n();
        push_sync_sentinel(toasts);
        log_capture::install();
        log_capture::take_events();

        // Act
        handle_home_sync_error(toasts, i18n, None, OrigaError::SessionExpired).await;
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
