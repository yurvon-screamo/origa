//! Self-hosted Umami analytics: runtime tracker injection.
//!
//! The tracker `<script>` is injected from WASM instead of being hardcoded in
//! `index.html` so that CI builds can compile it out: `build.rs` emits an
//! empty `UMAMI_WEBSITE_ID` when `UMAMI_DISABLED=1` is set (e2e headless runs,
//! android-smoke emulator), and an empty value makes [`inject_umami`] a no-op.
//! A static tag cannot be muted per build and would leak CI's
//! localhost/tauri.localhost traffic into production analytics. See ADR-054
//! (injection mechanism) and its 2026-10 self-host amendment (the provider
//! moved from Umami Cloud to the project-owned instance on Railway).
//!
//! When tracking is enabled and no explicit `UMAMI_WEBSITE_ID` was set, the
//! website id default follows the build context: a real `ORIGA_VERSION`
//! (CI surfaces) reports to the production app website «Origa App», local builds
//! (unset/empty/`"dev"`) report to the dev website «Origa (dev)» on the same
//! instance — dev/e2e/shots traffic stays out of the production dashboard
//! while remaining fully visible in its own site (isolation task
//! 20261109071819). The tracking host is shared by both websites, so the CSP
//! and the cross-crate endpoint guards (`origa_ui/tests/umami_hosts.rs`)
//! are unaffected.

/// Self-hosted Umami tracker script (`umami.origa.uwuwu.net`, ADR-054
/// amendment). The host is pinned exactly (no wildcard) — it is also
/// allow-listed verbatim in the Tauri CSP (`tauri/build_config.rs::
/// build_csp`), where the same origin executes with Tauri IPC in reach.
pub(crate) const UMAMI_SCRIPT_SRC: &str = "https://umami.origa.uwuwu.net/script.js";

/// Collection endpoint pinned via `data-host-url`. On a self-hosted instance
/// the tracker's built-in default already equals the script origin, but the
/// ADR-054 post-mortem (the cloud tracker silently shipped beacons to
/// `gateway.umami.is` while the CSP pinned `cloud.umami.is`) makes an
/// explicit pin the standing discipline: the CSP and this attribute must
/// name the same host, whatever the bundled tracker's default drifts to.
pub(crate) const UMAMI_HOST_URL: &str = "https://umami.origa.uwuwu.net";

/// Inject the Umami tracker `<script>` into `<head>` before the app
/// mounts, so auto-tracking catches the initial pageview and (the tracker
/// patches the History API) every SPA navigation afterwards.
///
/// No-op when analytics was compiled out ([`analytics_enabled`]) or the
/// DOM is unavailable. Injection failure is non-fatal by design — losing
/// analytics must never break the app — so errors are logged, not propagated.
///
/// Note: `defer` is intentionally NOT set — it only affects parser-inserted
/// tags, and this script is inserted at runtime. Execution order is
/// irrelevant for the tracker (it reports the current URL when it runs).
pub(crate) fn inject_umami() {
    if !analytics_enabled() {
        return;
    }
    let website_id = env!("UMAMI_WEBSITE_ID");

    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(head) = document.head() else {
        return;
    };

    let script = document.create_element("script");
    let Ok(script) = script else {
        tracing::warn!("Umami tracker: <script> creation failed");
        return;
    };

    let attrs = [
        ("src", UMAMI_SCRIPT_SRC),
        ("data-website-id", website_id),
        ("data-host-url", UMAMI_HOST_URL),
        ("data-domains", &umami_data_domains()),
        ("data-do-not-track", "true"),
    ];
    for (name, value) in attrs {
        if script.set_attribute(name, value).is_err() {
            tracing::warn!("Umami tracker: setting attribute {name} failed");
            return;
        }
    }

    if head.append_child(&script).is_err() {
        tracing::warn!("Umami tracker: appending to <head> failed");
    }
}

/// Single mute predicate: analytics is compiled out when `build.rs` emitted
/// an empty `UMAMI_WEBSITE_ID` (`UMAMI_DISABLED=1` — e2e headless runs,
/// android-smoke emulator). Every analytics entry point (tracker injection,
/// programmatic events) gates on this one function.
pub(crate) fn analytics_enabled() -> bool {
    !env!("UMAMI_WEBSITE_ID").is_empty()
}

/// Fire-and-forget programmatic event through the injected tracker's
/// `umami.track(name, data)` contract (ADR-054 §5, programmatic slice).
///
/// Delivery is best-effort by design — losing analytics must never break
/// the app: a failed call is logged and dropped. When the tracker has not
/// executed yet (it loads asynchronously after injection, and events can
/// fire within the first hundreds of milliseconds of a page — cold start,
/// the resume jump to Scoring), the event goes into a bounded pending
/// queue flushed as soon as `window.umami` appears ([`enqueue_pending`]).
///
/// `props` become the tracker's event data object (visible in Umami's
/// event properties), so values must be strings per the tracker contract.
pub(crate) fn track_event(name: &str, props: &[(&str, &str)]) {
    use wasm_bindgen::JsCast;

    if !analytics_enabled() {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };

    let data = js_sys::Object::new();
    for (key, value) in props {
        let _set = js_sys::Reflect::set(
            &data,
            &wasm_bindgen::JsValue::from_str(key),
            &wasm_bindgen::JsValue::from_str(value),
        );
    }

    let umami = match js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("umami")) {
        Ok(umami) if !umami.is_undefined() && !umami.is_null() => umami,
        _ => {
            enqueue_pending(&window, name, &data);
            return;
        },
    };

    // `window.umami` can exist before `track` is callable (script
    // present but still initializing, or a partially-aborted load):
    // that is the same not-ready state as a missing tracker, so the
    // event queues instead of dropping. Defensive parity with the
    // absent-tracker branch, closed in 2026-12 (uwuwu#2594); no CI
    // sample has isolated this state yet — the attributed first-event
    // losses were e2e document handoffs (the event died with the
    // entry document's queue), not drops in a half-initialized
    // tracker. Pinned by
    // `track_event_queues_when_umami_present_without_track`.
    let track_fn = match js_sys::Reflect::get(&umami, &wasm_bindgen::JsValue::from_str("track")) {
        Ok(track) => match track.dyn_into::<js_sys::Function>() {
            Ok(track_fn) => track_fn,
            Err(_) => {
                enqueue_pending(&window, name, &data);
                return;
            },
        },
        Err(_) => {
            enqueue_pending(&window, name, &data);
            return;
        },
    };

    // `this` must be the `umami` object: the tracker exposes track as an
    // object method, and a detached call can lose its receiver.
    if let Err(error) = track_fn.call2(&umami, &wasm_bindgen::JsValue::from_str(name), &data) {
        tracing::warn!("Umami: track call failed for {name}: {error:?}");
    }
}

/// Poll interval and per-event give-up bound of the pending-event
/// flusher (uwuwu#2594 branch B): each queued event lives at most
/// [`PENDING_FLUSH_MAX_AGE_MS`] on its own clock; expiry drops only the
/// aged entries, fresher ones keep waiting. The 60 s bound is aligned
/// with the funnel delivery budget the e2e scenario waits on. The
/// former drop-all-at-10 s flusher timed the whole queue from the
/// first event and discarded everything queued with it — fresh
/// events included — whenever the tracker took longer than 10 s to
/// become callable (a code-level property of the old timer, not an
/// observed CI sample: the attributed first-event CI losses were
/// e2e document handoffs, see the telemetry Given). Past the bound
/// the tracker is considered absent (ad blocker, muted build) and
/// the entry is discarded instead of queueing forever.
const PENDING_FLUSH_INTERVAL_MS: u32 = 200;
const PENDING_FLUSH_MAX_AGE_MS: u32 = 60_000;
const PENDING_FLUSH_MAX_AGE_S: u32 = 60;

/// Enqueue snippet: defines `window.__umami_enqueue` (idempotent singleton
/// guard inside) and calls it. Compiled ONCE per session ([`enqueue_pending`]
/// keeps it in a thread-local) — the snippet is large enough that
/// re-compiling it per event would be wasteful.
const ENQUEUE_JS: &str = r#"
    if (!window.__umami_enqueue) {
        window.__umami_pending = [];
        window.__umami_enqueue = function (name, data) {
            window.__umami_pending.push({ name: name, data: data, enqueuedAt: Date.now() });
            if (window.__umami_flush_timer) return;
            window.__umami_flush_timer = setInterval(function () {
                // Per-event expiry (uwuwu#2594 branch B): only entries
                // older than the bound drop — on their own clocks — so a
                // slow tracker load no longer discards freshly queued
                // events together with the first one. The snippet runs
                // outside the Rust stack, so the browser console is the
                // only channel for the drop warn.
                var now = Date.now();
                var kept = [];
                var dropped = 0;
                for (var i = 0; i < window.__umami_pending.length; i++) {
                    var entry = window.__umami_pending[i];
                    if (now - entry.enqueuedAt > {max_age_ms}) {
                        dropped++;
                    } else {
                        kept.push(entry);
                    }
                }
                if (dropped > 0) {
                    console.warn(
                        'Umami: dropped ' + dropped +
                            ' queued event(s) older than {max_age_s}s without tracker'
                    );
                }
                window.__umami_pending = kept;
                if (window.umami && typeof window.umami.track === 'function') {
                    clearInterval(window.__umami_flush_timer);
                    window.__umami_flush_timer = null;
                    var pending = window.__umami_pending.splice(0);
                    for (var j = 0; j < pending.length; j++) {
                        try {
                            window.umami.track(pending[j].name, pending[j].data);
                        } catch (e) {}
                    }
                    return;
                }
                if (kept.length === 0) {
                    clearInterval(window.__umami_flush_timer);
                    window.__umami_flush_timer = null;
                }
            }, {interval_ms});
        };
    }
    window.__umami_enqueue(name, data);
"#;

/// Queues an event for `window.umami` and installs the one-shot flusher
/// (idempotent). The flusher lives entirely in the JS snippet: on each tick
/// it drops entries past the per-event bound (with a console warn), then
/// waits for a usable tracker and drains the survivors in FIFO order —
/// preserving event order — and clears itself.
fn enqueue_pending(window: &web_sys::Window, name: &str, data: &js_sys::Object) {
    thread_local! {
        static ENQUEUE_FN: js_sys::Function = js_sys::Function::new_with_args(
            "name, data",
            ENQUEUE_JS
                .replace("{max_age_ms}", &PENDING_FLUSH_MAX_AGE_MS.to_string())
                .replace("{max_age_s}", &PENDING_FLUSH_MAX_AGE_S.to_string())
                .replace("{interval_ms}", &PENDING_FLUSH_INTERVAL_MS.to_string())
                .as_str(),
        );
    }

    ENQUEUE_FN.with(|enqueue| {
        if let Err(error) = enqueue.call2(window, &wasm_bindgen::JsValue::from_str(name), data) {
            tracing::warn!("Umami: enqueue of {name} failed: {error:?}");
        }
    });
}

/// `data-domains` hostname allow-list: the production web app plus the
/// origins Tauri serves desktop builds from — Windows/Android
/// `tauri.localhost`, Linux `http://localhost` and macOS `tauri://localhost`
/// (both normalize to hostname `localhost`). Any other host (dev mirrors,
/// staging) is silently not tracked.
///
/// The web app host is derived from `TRAILBASE_URL` rather than hardcoded so
/// the domain has a single source of truth (`build_defaults.rs`) — the two
/// are deployed on the same host.
fn umami_data_domains() -> String {
    let trailbase = env!("TRAILBASE_URL");
    let without_scheme = trailbase
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    // Strip an optional port; `TRAILBASE_URL` is scheme://host[:port] with no
    // path in every supported configuration.
    let app_host = match without_scheme.split_once(':') {
        Some((host, _)) => host,
        None => without_scheme,
    };
    format!("{app_host},tauri.localhost,localhost")
}
