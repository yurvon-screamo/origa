//! Minimal WASM tracing layer with level-aware console routing.
//!
//! Replaces `tracing-wasm` (0.2.1), which routed every level through
//! `console.log` — the dead delivery story (why native `error!` events
//! never reached Sentry) lives in the ADR-036 addendum.
//!
//! Routing (see [`ConsoleRoute`]):
//! - ERROR → `console.error` + direct Sentry capture via
//!   `crate::sentry::capture_exception`.
//! - WARN → `console.warn` — breadcrumbs.
//! - INFO / DEBUG → `console.info` / `console.debug`.
//!
//! Max level is pinned per build profile: dev = DEBUG, release = INFO
//! (see `lib.rs::init_tracing`).

use tracing::Level;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;
use wasm_bindgen::JsValue;

/// What the layer does with an event of the given level.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ConsoleRoute {
    /// `console.error` + a direct Sentry event — the revived error channel.
    Error,
    /// `console.warn` — breadcrumbs only.
    Warn,
    /// `console.info`.
    Info,
    /// `console.debug`.
    Debug,
}

/// Pure routing table: tracing level → console route (ADR-086 style).
pub(crate) fn route_level(level: Level) -> ConsoleRoute {
    match level {
        Level::ERROR => ConsoleRoute::Error,
        Level::WARN => ConsoleRoute::Warn,
        Level::INFO => ConsoleRoute::Info,
        Level::DEBUG | Level::TRACE => ConsoleRoute::Debug,
    }
}

/// Browser-online reader — one of the two inputs of the severity gate's
/// offline verdict (the other is the probe verdict `CdnUnreachable`).
/// `navigator.onLine` at the moment of failure: the same truth
/// `ConnectivityStore::new()` seeds its signal with, readable from
/// background loaders without threading a leptos store through their
/// signatures.
///
/// Host builds (unit tests) answer deterministically "online": `window()`
/// panics off-wasm, and the gate itself is exercised by the wasm tests
/// (`wasm_tests` below), not by the environment.
pub(crate) fn is_browser_online() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .map(|w| w.navigator().on_line())
            .unwrap_or(true)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        true
    }
}

/// Once-per-episode guard for the root incident (uwuwu#1454): the
/// unavailability episode starts when the verdict is set and ends when it
/// is cleared (`cdn_provider::clear_cdn_unreachable` resets this guard).
/// The dedup lives here, next to the emitter, so the verdict marker in
/// `cdn_provider::mark_cdn_unreachable` stays branch-free — that module
/// owns the flag, the observability layer owns the reporting semantics.
#[cfg(any(target_arch = "wasm32", test))]
static CDN_INCIDENT_REPORTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Reports the CDN-unreachable verdict itself — the root incident of the
/// offline-first pipeline (uwuwu#1454 round 6 review). When the startup
/// probe or the manifest fetch proves the CDN unreachable, ONE event lands
/// at the root per unavailability episode; the loaders' cascading failures
/// stay breadcrumbs through [`report_network_failure`]. Severity rests on
/// the browser claim alone: online claim + unreachable CDN is the
/// canonical incident (dead host / DNS / TLS while the user is online),
/// an offline claim is expected degradation.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn report_cdn_unreachable_incident(cause: &str) {
    // `cause` names the triggering root and the transport error together
    // (the callers pass e.g. "probe: …" / "manifest fetch: …"), so the
    // event does not have to name both roots blindly. Repeated marks
    // within one episode (several failing legs) stay breadcrumbs; a
    // cleared verdict starts a new episode and reports again.
    if CDN_INCIDENT_REPORTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if is_browser_online() {
        tracing::error!("CDN is unreachable ({cause}) (browser claims online)");
    } else {
        tracing::warn!("CDN is unreachable ({cause}) (offline)");
    }
}

/// Ends the current incident episode: the next `mark_cdn_unreachable`
/// reports its root again. Called when the verdict is cleared (Retry,
/// the browser `online` event).
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn reset_cdn_incident_episode() {
    CDN_INCIDENT_REPORTED.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// Single severity gate for the network invariant (uwuwu#1454, ADR-079
/// style): the ROOT incident of an unavailability episode is reported at
/// the probe/manifest point ([`report_cdn_unreachable_incident`]); every
/// downstream loader failure is a breadcrumb (`warn!`) while the CDN is
/// proven unreachable or the browser claims offline, and an incident
/// (`error!`) only when a load-bearing fetch fails while the browser
/// claims online and the CDN has not been proven unreachable. One helper
/// for every call site so the message shape and the level logic cannot
/// drift apart.
#[track_caller]
pub(crate) fn report_network_failure(message: &str) {
    // The offline verdict never rests on `navigator.onLine` alone —
    // ADR-053 §2: WKWebView (tauri://localhost prod builds) lies in both
    // directions, onLine only decides whether to probe. The verdict
    // combines the browser signal with the startup probe's verified
    // verdict (`CdnUnreachable`: set by the manifest probe / a stalled
    // manifest fetch, cleared by Retry and the browser `online` event —
    // never set from `onLine` alone). The root of such an episode is
    // reported by `report_cdn_unreachable_incident`; this gate keeps the
    // cascade out of Sentry. Known residual (owner fork, uwuwu#1454
    // round 6): a spurious `onLine=false` while the CDN is actually
    // reachable under-reports to breadcrumbs — disproving the browser's
    // offline claim would need a probe per failure, which the loaders
    // cannot afford.
    let offline = !is_browser_online() || crate::repository::cdn_provider::is_cdn_unreachable();
    // The source locator rides on the message (#[track_caller] + a short
    // "src/…:line" suffix): one shared gate would otherwise point every
    // event at this helper instead of the failing call site.
    let loc = std::panic::Location::caller();
    let full_path = loc.file();
    let short_file = full_path
        .rsplit_once("src/")
        .map(|(_, tail)| format!("src/{tail}"))
        .unwrap_or_else(|| full_path.to_string());
    if offline {
        tracing::warn!("{message} (offline) [{short_file}:{}]", loc.line());
    } else {
        tracing::error!("{message} [{short_file}:{}]", loc.line());
    }
}

/// Collects a tracing event's fields: the `message` field plus any
/// structured fields rendered as `key=value` suffixes.
#[derive(Default)]
struct FieldVisitor {
    message: Option<String>,
    fields: Vec<(String, String)>,
}

impl tracing::field::Visit for FieldVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = Some(format!("{value:?}"));
        } else {
            self.fields
                .push((field.name().to_owned(), format!("{value:?}")));
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            self.message = Some(value.to_owned());
        } else {
            self.fields
                .push((field.name().to_owned(), value.to_owned()));
        }
    }
}

impl FieldVisitor {
    /// One-line rendering: `message key1=value1 key2=value2`.
    fn render(&self) -> String {
        let mut text = self
            .message
            .clone()
            .unwrap_or_else(|| "(no message)".to_owned());
        for (k, v) in &self.fields {
            text.push_str(&format!(" {k}={v}"));
        }
        text
    }
}

/// The level-aware console + Sentry layer. Max-level filtering happens in
/// the subscriber stack (`LevelFilter`), mirroring the previous
/// `WASMLayerConfigBuilder::set_max_level` contract.
pub(crate) struct ConsoleSentryLayer;

impl ConsoleSentryLayer {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl<S: tracing::Subscriber> Layer<S> for ConsoleSentryLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: Context<'_, S>) {
        let route = route_level(*event.metadata().level());

        let mut visitor = FieldVisitor::default();
        event.record(&mut visitor);
        let mut text = visitor.render();

        // Source locator: the Sentry event's stack points at this layer's
        // capture call, not at the `error!` site — without the locator the
        // originating line is unrecoverable from the event (uwuwu#1454).
        let meta = event.metadata();
        match (meta.file(), meta.line()) {
            (Some(f), Some(l)) => text.push_str(&format!(" [{f}:{l}]")),
            (Some(f), None) => text.push_str(&format!(" [{f}]")),
            _ => {},
        }

        match route {
            ConsoleRoute::Error => {
                web_sys::console::error_1(&JsValue::from_str(&text));
                // A real Error object via the eager captureException export
                // → the event carries a stack for grouping (ADR-036).
                crate::sentry::capture_exception(&text);
            },
            ConsoleRoute::Warn => web_sys::console::warn_1(&JsValue::from_str(&text)),
            ConsoleRoute::Info => web_sys::console::info_1(&JsValue::from_str(&text)),
            ConsoleRoute::Debug => web_sys::console::debug_1(&JsValue::from_str(&text)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Routing table pinned: ERROR captures, WARN breadcrumbs-only,
    /// INFO/DEBUG plain console.
    #[test]
    fn route_table_is_pinned() {
        assert_eq!(route_level(Level::ERROR), ConsoleRoute::Error);
        assert_eq!(route_level(Level::WARN), ConsoleRoute::Warn);
        assert_eq!(route_level(Level::INFO), ConsoleRoute::Info);
        assert_eq!(route_level(Level::DEBUG), ConsoleRoute::Debug);
        assert_eq!(route_level(Level::TRACE), ConsoleRoute::Debug);
    }

    /// Field rendering: message first, structured fields appended.
    #[test]
    fn visitor_renders_message_and_fields() {
        let v = FieldVisitor {
            message: Some("Failed to load chunk 3".to_owned()),
            fields: vec![("chunk_id".to_owned(), "3".to_owned())],
        };
        assert_eq!(v.render(), "Failed to load chunk 3 chunk_id=3");
    }

    /// Missing message degrades gracefully (never panics in the layer).
    #[test]
    fn visitor_without_message_renders_placeholder() {
        let v = FieldVisitor::default();
        assert_eq!(v.render(), "(no message)");
    }
}

/// The network-invariant gate pinned live (uwuwu#1454 review rounds 2–4:
/// these tests drive the actual gate through both navigator states and
/// the probe verdict). Run on the wasm target only: `OnlineOverride` and
/// `CdnUnreachable` need a real `navigator` and the repository state.
#[cfg(all(target_arch = "wasm32", test))]
mod wasm_tests {
    use super::*;
    use crate::core::log_capture;
    use crate::core::tauri_mock::OnlineOverride;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    #[wasm_bindgen_test]
    fn report_network_failure_online_is_error() {
        let _online = OnlineOverride::install(true);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        log_capture::install();
        log_capture::take_events();
        // The caller locator must point at the line below, not at the
        // gate's internals — `line!()` evaluated on the adjacent line pins
        // it without asserting a hand-copied constant.
        let call_line = std::line!() + 1;
        report_network_failure("X fetch failed: chunk 7, boom");
        let events = log_capture::take_events();
        assert_eq!(events.len(), 1, "exactly one event online, got {events:?}");
        assert_eq!(
            events[0].0,
            tracing::Level::ERROR,
            "online failure = incident"
        );
        assert!(events[0].1.contains("X fetch failed"), "message preserved");
        // The #[track_caller] locator (prefixed "[src/", caller's file:line)
        // rides on the message; the tracing layer appends its own second
        // locator with the "[origa_ui/src/" prefix — the two are told apart
        // by the prefix, and this assert pins the caller's one
        // (uwuwu#1454 round 6 review).
        assert!(
            events[0]
                .1
                .contains(&format!("[src/tracing_console.rs:{call_line}]")),
            "caller locator points at the exact call line: {}",
            events[0].1
        );
        assert!(
            !events[0].1.contains("(offline)"),
            "online message must not carry the offline marker"
        );
    }

    #[wasm_bindgen_test]
    fn cdn_unreachable_transition_online_is_one_root_error_event() {
        // The root incident of an unavailability episode (uwuwu#1454 round
        // 6 review): an online user whose CDN host is dead (refusal, DNS,
        // TLS, idle timeout) must leave one event at the probe/manifest
        // root — silence here re-opened audit hole #2 in round 4.
        let _online = OnlineOverride::install(true);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        log_capture::install();
        log_capture::take_events();

        crate::repository::cdn_provider::mark_cdn_unreachable("test: host dead");
        // A second mark inside the same episode is deduplicated: the flag
        // is already set, the root is already reported.
        crate::repository::cdn_provider::mark_cdn_unreachable("test: host dead");

        let events = log_capture::take_events();
        crate::repository::cdn_provider::clear_cdn_unreachable();
        assert_eq!(
            events.len(),
            1,
            "one root event per episode, got {events:?}"
        );
        assert_eq!(
            events[0].0,
            tracing::Level::ERROR,
            "online claim + unreachable CDN = the canonical incident"
        );
        assert!(
            events[0].1.contains("CDN is unreachable"),
            "root identity in the message: {}",
            events[0].1
        );
        assert!(
            events[0].1.contains("test: host dead"),
            "the transport cause rides on the root event: {}",
            events[0].1
        );
    }

    #[wasm_bindgen_test]
    fn cdn_unreachable_transition_offline_is_root_warn_event() {
        // An honest offline claim degrades the root report too: the
        // episode is expected, not an incident.
        let _offline = OnlineOverride::install(false);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        log_capture::install();
        log_capture::take_events();

        crate::repository::cdn_provider::mark_cdn_unreachable("test: host dead");

        let events = log_capture::take_events();
        crate::repository::cdn_provider::clear_cdn_unreachable();
        assert_eq!(events.len(), 1, "got {events:?}");
        assert_eq!(events[0].0, tracing::Level::WARN);
        assert!(events[0].1.contains("(offline)"), "{}", events[0].1);
    }

    #[wasm_bindgen_test]
    fn report_network_failure_probe_unreachable_beats_online_claim() {
        // ADR-053 §2 direction: the browser claims online, but the startup
        // probe already proved the CDN unreachable (WKWebView lying
        // `onLine=true`) — the cascade must degrade to breadcrumbs; the
        // episode's ONE root event already landed at the probe point.
        let _online = OnlineOverride::install(true);
        crate::repository::cdn_provider::mark_cdn_unreachable("test: host dead");
        log_capture::install();
        log_capture::take_events(); // drain the root event from the mark
        report_network_failure("Failed to load probe-direction-res: dead");
        let events = log_capture::take_events();
        crate::repository::cdn_provider::clear_cdn_unreachable();
        assert_eq!(events.len(), 1, "got {events:?}");
        assert_eq!(
            events[0].0,
            tracing::Level::WARN,
            "probe-unreachable verdict wins over the online claim"
        );
        assert!(events[0].1.contains("(offline)"), "{}", events[0].1);
    }

    #[wasm_bindgen_test]
    fn report_network_failure_probe_reachable_online_is_error() {
        // The probe has NOT proven the CDN unreachable (flag cleared, the
        // state after a normal online start): an online failure stays an
        // incident.
        let _online = OnlineOverride::install(true);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        log_capture::install();
        log_capture::take_events();
        report_network_failure("Failed to load probe-direction-res: dead");
        let events = log_capture::take_events();
        assert_eq!(events.len(), 1, "got {events:?}");
        assert_eq!(events[0].0, tracing::Level::ERROR);
    }

    #[wasm_bindgen_test]
    fn report_network_failure_offline_is_warn_with_marker() {
        let _offline = OnlineOverride::install(false);
        log_capture::install();
        log_capture::take_events();
        report_network_failure("X fetch failed: chunk 7, boom");
        let events = log_capture::take_events();
        assert_eq!(events.len(), 1, "exactly one event offline, got {events:?}");
        assert_eq!(
            events[0].0,
            tracing::Level::WARN,
            "offline failure = expected degradation"
        );
        assert!(
            events[0].1.contains("(offline)"),
            "offline message carries the marker: {}",
            events[0].1
        );
    }
}
