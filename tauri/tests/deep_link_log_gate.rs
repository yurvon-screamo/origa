//! Structural pin: the `deep-link://new-url` host handler must never log a
//! raw payload or a raw URL (uwuwu#2293, owner variant A).
//!
//! OAuth callbacks arrive as `origa://auth/callback?code=…&state=…`; logging
//! them whole sends authorization codes to Sentry Logs/breadcrumbs and to
//! Android logcat. The handler must log only the summarizer output
//! (`deep_link_log::summarize_payload` / `summarize_url`): scheme + path
//! without query/fragment, plus the URL count. The `deep-link-received`
//! emit still carries the original URL unchanged.
//!
//! The pin is positive as well as negative (plan-review Low-2): all five
//! log prefixes must be present, in order, the summarizer must be called
//! for both the payload lines and both per-URL lines, the parse-failure
//! line must carry only the payload byte length, and the emit of the
//! original URL must survive. Whitespace is stripped before matching so
//! `cargo fmt` reflow does not break the pin.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
fn handler_block(lib_rs: &str) -> String {
    let start = lib_rs
        .find("app.listen(\"deep-link://new-url\"")
        .expect("deep-link listener registration missing from lib.rs — handler moved?");
    let end = lib_rs[start..]
        .find("listener for 'deep-link://new-url' registered")
        .expect("listener-registered log line missing — handler block boundary moved?")
        + start;
    lib_rs[start..end].to_string()
}

fn squash(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn get_current_block(lib_rs: &str) -> String {
    let start = lib_rs
        .find("fn get_current_deep_link")
        .expect("get_current_deep_link command missing from lib.rs — command moved?");
    let end = lib_rs[start..]
        .find("#[cfg_attr(mobile, tauri::mobile_entry_point)]")
        .expect("mobile_entry_point marker missing — get_current block boundary moved?")
        + start;
    lib_rs[start..end].to_string()
}

#[test]
fn deep_link_handler_logs_only_summarized_values() {
    let lib_rs = include_str!("../src/lib.rs");
    let block = squash(&handler_block(lib_rs));

    // Positive: the five log prefixes, in handler order.
    let prefixes = [
        "[deep-link]hostreceivedpluginchannelevent:",
        "[deep-link]received'deep-link://new-url'event,payload:",
        "[deep-link]checkingurl:",
        "[deep-link]emitting'deep-link-received'withurl:",
        "[deep-link]failedtoparsepayloadasVec<String>",
    ];
    let mut positions = Vec::new();
    for prefix in prefixes {
        let pos = block
            .find(prefix)
            .unwrap_or_else(|| panic!("log prefix `{prefix}` missing from the deep-link handler"));
        positions.push(pos);
    }
    assert!(
        positions.windows(2).all(|w| w[0] < w[1]),
        "the five deep-link log lines must keep their handler order; \
         positions: {positions:?}"
    );

    // Positive: summarizer wiring — payload summarized once and reused by
    // both receipt lines, each per-URL line summarizes its URL, and the
    // parse-failure line carries only the byte length.
    assert!(
        block.contains("deep_link_log::summarize_payload(payload)"),
        "payload lines must log deep_link_log::summarize_payload(payload), \
         never the raw payload"
    );
    assert_eq!(
        block.matches("deep_link_log::summarize_url(url)").count(),
        2,
        "both per-URL log lines (checking / emitting) must log \
         deep_link_log::summarize_url(url)"
    );
    assert!(
        block.contains("payload.len()"),
        "the parse-failure line must carry only the payload byte length"
    );
    // The summary variable must actually reach both receipt lines
    // (definition + logcat line + tracing line), not just be computed:
    // variant A keeps the delivery diagnostics, it does not blank them.
    assert_eq!(
        block.matches("payload_summary").count(),
        3,
        "payload_summary must be logged by both the logcat line and the \
         tracing line (one definition, two uses)"
    );

    // Positive: functional delivery unchanged — emit carries the raw URL.
    assert!(
        block.contains("emit(\"deep-link-received\",url)"),
        "the 'deep-link-received' emit must keep carrying the original URL"
    );

    // Negative: no raw payload / raw URL interpolation in any log call.
    for raw in [
        "event:{payload}",
        "payload:{}\",payload)",
        "checkingurl:{}\",url",
        "withurl:{}\",url",
        "Vec<String>:{}\",payload",
        "Vec<String>({payload})",
    ] {
        assert!(
            !block.contains(raw),
            "raw value interpolation `{raw}` reached a deep-link log call — \
             authorization codes must not be logged (uwuwu#2293)"
        );
    }
}

/// The throttled pull log in `get_current_deep_link` (uwuwu#2869) returns
/// oauth URLs with `?code=` to its product consumers, so it is graded by
/// the same variant-A rule as the handler above: positive pin on
/// `summarize_url`, negative pin on the raw URL interpolation, and the
/// throttle state (call counter + last logged summary) present.
#[test]
fn get_current_pull_log_summarizes_and_throttles() {
    let lib_rs = include_str!("../src/lib.rs");
    let block = squash(&get_current_block(lib_rs));

    assert!(
        block.contains("[deep-link]get_currentpull:"),
        "the throttled pull log line `[deep-link] get_current pull:` must exist"
    );
    assert!(
        block.contains("deep_link_log::summarize_url(url)"),
        "the pull log must summarize through deep_link_log::summarize_url(url), \
         never the raw URL"
    );
    assert!(
        block.contains("AtomicUsize"),
        "the pull throttle must keep a call counter (AtomicUsize)"
    );
    assert!(
        block.contains("Mutex<Option<String>>"),
        "the pull throttle must keep the last logged summary (Mutex<Option<String>>)"
    );
    for raw in ["get_currentpull:{}\",url", "pull:{url}", "pull:{}\",url"] {
        assert!(
            !block.contains(raw),
            "raw URL interpolation `{raw}` reached the get_current pull log — \
             authorization codes must not be logged (uwuwu#2293)"
        );
    }
}
