//! The CDN-unreachable verdict: process-global flag, fetch policy,
//! and the refusal error. One episode reports once (tracing_console).

use origa::domain::OrigaError;

/// Outcome of the cache-first policy for one resource (ADR-053).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchDecision {
    ServeFromCache,
    FetchFromNetwork,
    FailOffline,
}

/// Pure form of the provider policy: a cache hit always wins; a miss
/// goes to the network unless the CDN was already proven unreachable
/// this run (instant refusal instead of a doomed request).
pub fn fetch_decision(cache_hit: bool, cdn_unreachable: bool) -> FetchDecision {
    if cache_hit {
        FetchDecision::ServeFromCache
    } else if cdn_unreachable {
        FetchDecision::FailOffline
    } else {
        FetchDecision::FetchFromNetwork
    }
}

/// Process-global "the CDN is not reachable" verdict. Set by the
/// startup manifest probe / a non-HTTP (stalled or refused) manifest
/// fetch / a manifest payload that failed to parse (a broken manifest
/// also refuses the cache-first legs). Cleared by
/// Retry and by the browser `online` event. A false positive only costs
/// one extra attempt after the clear; a false negative hangs the app —
/// which is why it is never set from `navigator.onLine` alone.
static CDN_UNREACHABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(any(target_arch = "wasm32", test))]
pub fn mark_cdn_unreachable(cause: &str) {
    // Recording the verdict reports the root incident of the loading
    // pipeline (uwuwu#1454 round 6 review): an online user whose CDN
    // host is dead (refusal, DNS, TLS, idle timeout) used to leave zero
    // events. The once-per-episode dedup and the severity routing live
    // with the emitter (`tracing_console::report_cdn_unreachable_incident`);
    // this module owns only the verdict flag — marking is a store plus a
    // delegation, no branching.
    CDN_UNREACHABLE.store(true, std::sync::atomic::Ordering::Release);
    crate::tracing_console::report_cdn_unreachable_incident(cause);
}

pub fn is_cdn_unreachable() -> bool {
    CDN_UNREACHABLE.load(std::sync::atomic::Ordering::Acquire)
}

pub fn clear_cdn_unreachable() {
    CDN_UNREACHABLE.store(false, std::sync::atomic::Ordering::Release);
    // The episode is over: the next unavailability reports its root
    // again. The cfg mirrors the incident fn (host prod builds carry the
    // flag without the observability layer).
    #[cfg(any(target_arch = "wasm32", test))]
    crate::tracing_console::reset_cdn_incident_episode();
}

/// Marker for the instant refusal errors produced under the
/// unreachable flag (distinct from idle timeouts and HTTP failures).
/// Consumed by the retry gate (`should_retry_after_error`).
pub struct CdnUnreachableError;

impl CdnUnreachableError {
    pub fn is_match(error: &OrigaError) -> bool {
        matches!(
            error,
            OrigaError::NetworkError { reason, .. } if reason.starts_with(UNREACHABLE_MARKER)
        )
    }
}

const UNREACHABLE_MARKER: &str = "cdn unreachable";

pub(super) fn cdn_unreachable_error(url: &str) -> OrigaError {
    OrigaError::NetworkError {
        url: url.to_string(),
        reason: format!("{UNREACHABLE_MARKER}: skipping request after probe verdict"),
    }
}
