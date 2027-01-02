use super::app_routes::main_bottom_pad_for;
use super::startup_pipeline::{
    FailureSeverity, load_failure_verdict, recovery_plan, retry_plan, should_retry_after_error,
    tracked,
};
use leptos::prelude::*;
use origa::domain::OrigaError;

#[test]
fn bottom_pad_reserves_tab_bar_clearance_where_the_bar_is_visible() {
    // Arrange: authenticated shell on a regular (nav-bar) route.
    // Act
    let with_bar = main_bottom_pad_for(true, "/home");
    let with_bar_subroute = main_bottom_pad_for(true, "/words/ペン");

    // Assert: the shell reserves the bar's clearance (#845), the bar
    // itself already carries the device inset as padding.
    assert_eq!(with_bar, " app-main-with-nav");
    assert_eq!(with_bar_subroute, " app-main-with-nav");
}

#[test]
fn bottom_pad_reserves_the_device_inset_where_the_bar_is_hidden() {
    // Arrange: fullscreen flows hide the bar, so the edge-to-edge
    // WebView needs the bottom inset reserved directly — otherwise the
    // last controls slide under the translucent Android system nav
    // (Samsung 3-button).
    // Act
    let lesson = main_bottom_pad_for(true, "/lesson");
    let onboarding = main_bottom_pad_for(true, "/onboarding");

    // Assert
    assert_eq!(lesson, " pb-safe-b");
    assert_eq!(onboarding, " pb-safe-b");
}

#[test]
fn bottom_pad_reserves_the_device_inset_when_unauthenticated() {
    // Arrange: login hides the bar too (no session → no bar).
    // Act
    let login = main_bottom_pad_for(false, "/login");
    let home_unauth = main_bottom_pad_for(false, "/home");

    // Assert
    assert_eq!(login, " pb-safe-b");
    assert_eq!(home_unauth, " pb-safe-b");
}

async fn succeeding_loader() -> Result<(), OrigaError> {
    Ok(())
}

async fn failing_loader() -> Result<(), OrigaError> {
    Err(OrigaError::TokenizerError {
        reason: "tracked loader probe".to_string(),
    })
}

#[test]
fn tracked_success_sets_the_readiness_flag() {
    // Arrange: signals live in the reactive arena — create, run and
    // assert inside one Owner scope (the project's signal-test
    // pattern), so the tests behave identically with and without the
    // `sandboxed-arenas` feature unification.
    Owner::new().with(|| {
        let flag = RwSignal::new(false);

        // Act
        let result = futures::executor::block_on(tracked(
            "probe",
            flag,
            FailureSeverity::Warn,
            succeeding_loader,
        ));

        // Assert
        assert!(result.is_ok());
        assert!(flag.get_untracked());
    });
}

#[test]
fn tracked_failure_sets_the_flag_and_propagates_the_error() {
    // Arrange
    Owner::new().with(|| {
        let flag = RwSignal::new(false);

        // Act
        let result = futures::executor::block_on(tracked(
            "probe",
            flag,
            FailureSeverity::Error,
            failing_loader,
        ));

        // Assert: readiness must be signalled even on failure — the
        // overlay counter may not stall on a resource that will never
        // load.
        assert!(result.is_err());
        assert!(flag.get_untracked());
    });
}

#[test]
fn retry_policy_skips_stalled_and_unreachable_failures() {
    use crate::repository::cdn_provider::{clear_cdn_unreachable, mark_cdn_unreachable};

    // This test mutates the process-global unreachable flag. It is
    // the ONLY native test allowed to do so — a second one would
    // race under parallel `cargo test`. Keep the mark/clear bracket
    // tight if you extend it.
    // Transient failures on a live network still retry.
    let http_500 = OrigaError::NetworkError {
        url: "probe".to_string(),
        reason: "HTTP 500".to_string(),
    };
    assert!(should_retry_after_error(&http_500));

    // An idle-timeout stall never retries: the neighbour already
    // proved the network dead (ADR-053, R3-C1).
    let stalled = OrigaError::NetworkError {
        url: "probe".to_string(),
        reason: "idle timeout after 10000 ms without data".to_string(),
    };
    assert!(!should_retry_after_error(&stalled));

    // An instant refusal produced under the unreachable verdict
    // never retries either.
    let refused = OrigaError::NetworkError {
        url: "probe".to_string(),
        reason: "cdn unreachable: skipping request after probe verdict".to_string(),
    };
    assert!(!should_retry_after_error(&refused));

    // A proven-unreachable CDN makes any failure terminal for now.
    mark_cdn_unreachable("test");
    assert!(!should_retry_after_error(&http_500));
    clear_cdn_unreachable();
}

fn network_fail() -> OrigaError {
    OrigaError::NetworkError {
        url: "probe".to_string(),
        reason: "Failed to fetch".to_string(),
    }
}

#[test]
fn full_critical_failure_demands_the_error_screen() {
    let all_failed = [
        Err(network_fail()),
        Err(network_fail()),
        Err(network_fail()),
        Err(network_fail()),
        Err(network_fail()),
    ];
    assert!(load_failure_verdict(&all_failed));
}

#[test]
fn partial_critical_failure_keeps_the_app_open() {
    let partial = [
        Err(network_fail()),
        Ok(()),
        Err(network_fail()),
        Ok(()),
        Ok(()),
    ];
    assert!(!load_failure_verdict(&partial));

    let all_ok = [Ok(()), Ok(()), Ok(()), Ok(()), Ok(())];
    assert!(!load_failure_verdict(&all_ok));
}

#[test]
fn recovery_plan_schedules_recovery_for_partial_critical_failure() {
    // Arrange: vocabulary, kanji and grammar stalled (the uwuwu#3080
    // incident), phrases and kanji components loaded.
    let partial = [true, false, true, true, false];

    // Act
    let plan = recovery_plan(&partial);

    // Assert: deferred retries, shortest pause first.
    assert_eq!(plan, vec![5, 15, 30, 60]);
}

#[test]
fn recovery_plan_is_empty_without_failures_and_on_full_failure() {
    // Nothing failed: nothing to recover.
    assert!(recovery_plan(&[false, false, false, false, false]).is_empty());
    // Everything failed: the load-error screen with its own Retry
    // is already shown, a background retry would fight it.
    assert!(recovery_plan(&[true, true, true, true, true]).is_empty());
}

#[test]
fn retry_plan_resets_only_failed_readiness_flags() {
    // Domain slots tell success from failure: vocabulary and kanji
    // never installed their dictionaries (failed), phrases/grammar/
    // kanji components did (loaded) — their readiness flags stay as-is.
    let domain_loaded = [false, true, false, true, true];
    let readiness = [true, true, true, true, true];

    let reset = retry_plan(&domain_loaded, &readiness);

    assert_eq!(reset, vec![0, 2], "only failed resources restart");
}

#[test]
fn retry_plan_is_empty_when_everything_loaded() {
    let domain_loaded = [true, true, true, true, true];
    let readiness = [true, true, true, true, true];
    assert!(retry_plan(&domain_loaded, &readiness).is_empty());
}
