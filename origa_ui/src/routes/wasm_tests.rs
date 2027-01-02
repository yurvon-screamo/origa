use leptos::prelude::*;
use super::startup_pipeline::{FailureSeverity, tracked};
use crate::core::log_capture;
use crate::core::tauri_mock::OnlineOverride;
use origa::domain::OrigaError;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn failing_loader() -> impl Fn() -> std::future::Ready<Result<(), OrigaError>> + Clone + 'static {
    || {
        std::future::ready(Err(OrigaError::RepositoryError {
            reason: "test: cdn dead".to_owned(),
        }))
    }
}

#[wasm_bindgen_test]
async fn tracked_critical_failure_online_is_error() {
    let _online = OnlineOverride::install(true);
    let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
    let flag = RwSignal::new(false);
    log_capture::install();
    log_capture::take_events();

    let _ = tracked(
        "test-critical-res",
        flag,
        FailureSeverity::Error,
        failing_loader(),
    )
    .await;

    assert!(
        flag.get_untracked(),
        "the readiness flag flips on failure too"
    );
    let events = log_capture::take_events();
    assert!(
        events
            .iter()
            .any(|(level, m)| *level == tracing::Level::ERROR
                && m.contains("Failed to load test-critical-res")),
        "online critical failure = incident, got {events:?}"
    );
}

#[wasm_bindgen_test]
async fn tracked_critical_failure_offline_is_warn() {
    let _offline = OnlineOverride::install(false);
    let flag = RwSignal::new(false);
    log_capture::install();
    log_capture::take_events();

    let _ = tracked(
        "test-critical-res",
        flag,
        FailureSeverity::Error,
        failing_loader(),
    )
    .await;

    let events = log_capture::take_events();
    assert!(
        events
            .iter()
            .any(|(level, m)| *level == tracing::Level::WARN
                && m.contains("Failed to load test-critical-res")
                && m.contains("(offline)")),
        "offline critical failure = degradation, got {events:?}"
    );
    assert!(
        events
            .iter()
            .all(|(level, _)| *level != tracing::Level::ERROR),
        "an offline start must not emit critical incidents: {events:?}"
    );
}

#[wasm_bindgen_test]
async fn tracked_warn_severity_stays_warn_while_online() {
    let _online = OnlineOverride::install(true);
    let flag = RwSignal::new(false);
    log_capture::install();
    log_capture::take_events();

    let _ = tracked(
        "test-minor-res",
        flag,
        FailureSeverity::Warn,
        failing_loader(),
    )
    .await;

    let events = log_capture::take_events();
    assert!(
        events
            .iter()
            .any(|(level, m)| *level == tracing::Level::WARN
                && m.contains("Failed to load test-minor-res")),
        "warn-severity resources stay breadcrumbs online: {events:?}"
    );
}
