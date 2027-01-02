use super::fingerprint::event_fingerprint;
use super::init::build_init_js;
use super::inject::extract_public_key;

#[test]
fn extract_public_key_parses_standard_dsn() {
    let dsn = "https://abc123def456@o789.ingest.sentry.io/42";
    assert_eq!(extract_public_key(dsn), Some("abc123def456"));
}

#[test]
fn extract_public_key_rejects_missing_at() {
    assert_eq!(extract_public_key("https://sentry.io/42"), None);
}

#[test]
fn extract_public_key_rejects_empty_key() {
    assert_eq!(extract_public_key("https://@o1.ingest.sentry.io/1"), None);
}

#[test]
fn extract_public_key_handles_missing_scheme() {
    // Defensive: a DSN missing the scheme still has the key segment,
    // though Sentry itself would reject it. We parse leniently here and
    // let Sentry's own init fail if the value is unusable.
    assert_eq!(extract_public_key("abc@host/1"), Some("abc"));
}

#[test]
fn extract_public_key_rejects_empty_dsn() {
    assert_eq!(extract_public_key(""), None);
}

/// The bootstrap JS carries the `beforeSend` fingerprint for the
/// stack-less `RuntimeError: unreachable` family (uwuwu#1454): without
/// it Sentry splits one failure class across sibling issues (RUST-4/R
/// in the 30-day audit window).
#[test]
fn init_js_contains_unreachable_fingerprint() {
    let js = build_init_js(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    assert!(
        js.contains("beforeSend: function(event)"),
        "beforeSend must be wired into init"
    );
    assert!(
        js.contains("v.type === 'RuntimeError' && v.value === 'unreachable'"),
        "fingerprint trigger must match the SDK event shape (type/value)"
    );
    assert!(
        js.contains("['wasm-unreachable']"),
        "fingerprint family must be pinned"
    );
}

/// The dead console-capture path must be GONE from the bootstrap: SDK
/// v10 lazy-loads `captureConsoleIntegration`, so the `typeof` guard
/// silently produced an empty integrations list for months (uwuwu#1454,
/// delta-round 2). Error delivery goes through the direct
/// `captureException` bridge in the tracing layer — the bootstrap must
/// not reference the integration at all.
#[test]
fn init_js_has_no_console_capture_path() {
    let js = build_init_js(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    assert!(
        !js.contains("captureConsoleIntegration"),
        "captureConsoleIntegration must not be configured (dead in SDK v10)"
    );
}

/// A message captured before the loader switched the SDK on must wait
/// in the queue and leave from `sentryOnLoad` — the startup migration
/// counters run on the first tick, before the async loader lands.
#[test]
fn init_js_drains_messages_queued_before_the_loader() {
    let js = build_init_js(
        "https://abc123def456@o789.ingest.sentry.io/42",
        "1.0.0",
        "test",
    );
    assert!(
        js.contains("window.__pendingSentryMessages || []"),
        "the bootstrap must read the pre-loader queue"
    );
    assert!(
        js.contains("tags: pending[i].tags,"),
        "queued messages must be delivered with their tags"
    );
    assert!(
        js.contains("fingerprint: pending[i].fingerprint"),
        "queued messages must be delivered with their fingerprint"
    );
}

const DEGRADATION_MIC: &str = "capture capability unavailable on a platform that expects it: \
 features=live_microphone platform=windows reason=query_failed:timeout \
 [origa_ui/src/core/capabilities.rs:68]";
const DEGRADATION_OCR: &str = "capture capability unavailable on a platform that expects it: \
 features=native_ocr platform=windows reason=reported:false(native_ocr) \
 [origa_ui/src/core/capabilities.rs:68]";

fn fingerprint(text: &str) -> Vec<String> {
    event_fingerprint(text)
}

/// The class of a degradation event is its `features=` list.
#[test]
fn event_fingerprint_takes_features_token() {
    assert_eq!(
        fingerprint(DEGRADATION_MIC),
        ["ui", "src/core/capabilities.rs", "features=live_microphone"]
    );
}

/// A different feature list is a different class; a different `reason=`
/// or `raw=` is the same class.
#[test]
fn event_fingerprint_splits_features_and_joins_reason() {
    assert_ne!(fingerprint(DEGRADATION_MIC), fingerprint(DEGRADATION_OCR));
    let other_reason = DEGRADATION_MIC.replace("query_failed:timeout", "not_tauri raw=abc");
    assert_eq!(fingerprint(DEGRADATION_MIC), fingerprint(&other_reason));
}

/// `feature=` (the `native_picker` event) is checked after `features=`:
/// on a text with both tokens the class is the whole `features=` token,
/// not the `feature=s=…` tail of it.
#[test]
fn event_fingerprint_checks_features_before_feature() {
    let picker = "capture capability unavailable on a platform that expects it \
                 feature=native_picker platform=\"linux\" [origa_ui/src/core/capabilities.rs:76]";
    assert_eq!(
        fingerprint(picker),
        ["ui", "src/core/capabilities.rs", "feature=native_picker"]
    );
    let both = format!("{DEGRADATION_MIC} feature=native_picker");
    assert_eq!(fingerprint(&both), fingerprint(DEGRADATION_MIC));
}

/// Without a structural token the class is the message head: the text
/// up to the first `: ` or ` (`; the line number is not part of it.
#[test]
fn event_fingerprint_takes_message_head() {
    assert_eq!(
        fingerprint(
            "Example chunk fetch failed: chunk 7, Timeout(5s) [origa_ui/src/loaders/example_loader.rs:176]"
        ),
        [
            "ui",
            "src/loaders/example_loader.rs",
            "Example chunk fetch failed"
        ]
    );
    assert_eq!(
        fingerprint(
            "CacheStorage API unavailable (offline) [origa_ui/src/loaders/model_cache.rs:41]"
        ),
        [
            "ui",
            "src/loaders/model_cache.rs",
            "CacheStorage API unavailable"
        ]
    );
    assert_eq!(
        fingerprint(
            "Example chunk fetch failed: chunk 9 [origa_ui/src/loaders/example_loader.rs:200]"
        ),
        fingerprint(
            "Example chunk fetch failed: chunk 7 [origa_ui/src/loaders/example_loader.rs:176]"
        )
    );
}

/// A locator inside the message (`report_network_failure` carries one)
/// is not the event's file: the last locator wins.
#[test]
fn event_fingerprint_uses_the_last_locator() {
    assert_eq!(
        fingerprint(
            "CDN is unreachable [src/repository/x.rs:10] [origa_ui/src/tracing_console.rs:145]"
        ),
        ["ui", "src/tracing_console.rs", "CDN is unreachable"]
    );
}

/// A panic text is `panicked at <path>:<line>:<col>:` + newline +
/// message (`PanicHookInfo::to_string`, rustc 1.100): the file comes
/// from the header, the class from the message.
#[test]
fn event_fingerprint_reads_panic_header() {
    assert_eq!(
        fingerprint(
            "panicked at origa_ui/src/foo.rs:12:5:\ncalled `Option::unwrap()` on a `None` value"
        ),
        [
            "ui",
            "src/foo.rs",
            "called `Option::unwrap()` on a `None` value"
        ]
    );
}

/// No locator: the file is `no-file`, the class is the message head.
#[test]
fn event_fingerprint_without_locator() {
    assert_eq!(
        fingerprint("word_identity_cleanup"),
        ["ui", "no-file", "word_identity_cleanup"]
    );
}

/// A panic inside a dependency carries the build machine's registry
/// path; the fingerprint element is `<crate>/<file>` so the group does
/// not depend on the machine that built the bundle.
#[test]
fn event_fingerprint_normalizes_registry_path() {
    assert_eq!(
        fingerprint(
            "panicked at /home/builder/.cargo/registry/src/index.crates.io-6f17/\
             wasm-bindgen-0.2.128/src/lib.rs:10:3:\nsome dep panic"
        ),
        ["ui", "wasm-bindgen/lib.rs", "some dep panic"]
    );
    assert_eq!(
        fingerprint("panicked at /home/builder/checkout/origa_ui/src/foo.rs:12:5:\na local panic"),
        ["ui", "src/foo.rs", "a local panic"]
    );
}

/// The head is cut at 80 characters so a long message stays a group
/// key, not a paragraph.
#[test]
fn event_fingerprint_caps_the_head() {
    let long = "x".repeat(200);
    assert_eq!(
        fingerprint(&long),
        vec!["ui".to_owned(), "no-file".to_owned(), "x".repeat(80)]
    );
}

/// DSN/release/environment interpolate into the bootstrap config.
#[test]
fn init_js_interpolates_config() {
    let js = build_init_js("https://key@host/42", "9.9.9", "staging");
    assert!(js.contains("dsn: \"https://key@host/42\""));
    assert!(js.contains("release: \"9.9.9\""));
    assert!(js.contains("environment: \"staging\""));
}
