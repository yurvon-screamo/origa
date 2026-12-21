//! CI selftest feature probes (task 20261104060604, GH #854).
//!
//! The Android smoke job exercises a real feature path end-to-end: it fires
//! a deep link (`origa://selftest-ocr`), this module runs the probe and
//! reports the outcome through the native `selftest_marker` command. The
//! bridge exists because the smoke script needs a *stable, grep-able*
//! marker — its own `I/origa` tag, the ADR-063 marker precedent. Stage
//! diagnostics ride the console channel instead (uwuwu#2869): wry pipes
//! WebView console output to logcat as `Tauri/Console`, INFO-level
//! `tracing` reaches it in the release build, and that path does not
//! depend on the `selftest_marker` IPC bridge whose health is itself one
//! of the stages under diagnosis.
//!
//! Mounted on Android only: other platforms never see the deep link, so the
//! listener simply does not exist there (zero overhead, nothing to ignore).

use std::cell::RefCell;
use std::time::Duration;

use gloo_timers::future::TimeoutFuture;
use tracing::info;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use crate::core::device_ai;
use crate::core::platform::platform_name;
use crate::core::tauri::{event_listen_fn, invoke_promise, invoke_with_args, is_tauri};

/// Deep link fired by the Android smoke script to trigger the OCR probe.
const SELFTEST_OCR_URL: &str = "origa://selftest-ocr";

/// The native command that carries markers to logcat (Android) / tracing.
const CMD_SELFTEST_MARKER: &str = "selftest_marker";

/// The native JNI-resolve probe command (uwuwu#2461): resolves
/// `SecureAuthKv` and `ShareBuffer` over JNI on the Rust side and returns
/// the payload this module emits verbatim as the `[selftest] jni` marker.
const CMD_JNI_PROBE: &str = "jni_selftest_probe";

/// Fixed probe image: a 320x120 PNG rendering `日本語` in Noto Sans CJK
/// (black on white, generated with ImageMagick). Kept tiny on purpose —
/// it lives in the bundle.
const PROBE_IMAGE_B64: &str = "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";

/// Success requires any one of the rendered glyphs: recognizers segment
/// differently (`日本語` may come back as `日本 語` or with extras), but a
/// result without any expected glyph is a failed probe, not a pass.
const PROBE_EXPECTED_CHARS: &[char] = &['日', '本', '語'];

/// Pull-recovery cadence. The pushed `deep-link://new-url` event can stall
/// in the WebView delivery pipeline on warm (update-restarted) processes:
/// the plugin's Kotlin channel reaches the host listener instantly (the
/// `host received plugin channel event` JNI marker, task #1486) while the
/// pushed event reaches JS minutes late or never, and the smoke budget
/// expires red. `get_current_deep_link` commands are unaffected — the URL
/// is available to pull the moment the intent lands (the getCurrent bisect
/// in #1486), so a bounded poll turns the probe deterministic. The ticks
/// are ordinary JS timers and every tick also exercises the WebView IPC
/// the stalled push sits on. Same pull-over-push recovery the OAuth
/// contour ships as `start_resume_polling` (ADR-010), scoped to selftest
/// URLs.
const PULL_TICK_MS: u32 = 1500;
/// Bounded lifetime: covers the smoke script's selftest budget (120 s,
/// `SELFTEST_TIMEOUT_S` in android_smoke.sh) plus a 30 s margin (150 s),
/// then gives up — a probe-less user session stops ticking after two and
/// a half minutes. The margin is load-bearing (uwuwu#2869): this clock
/// starts at listener mount, the script's at the deep-link fire, so an
/// exactly-equal budget lets the poll expire first.
const PULL_TICKS: usize = 100;

/// Heartbeat cadence for the pull poll (uwuwu#2869): one INFO diag line
/// every 20 ticks (about 30 s) so a frozen renderer is distinguishable
/// from a poll that simply has not seen the link yet.
const PULL_HEARTBEAT_EVERY: usize = 20;

/// Classifies one pull result for the diag lines. The raw URL never
/// reaches a log line — oauth/shortcut URLs carry secrets in the query.
fn pull_class(url: Option<&str>) -> &'static str {
    match url {
        Some(url) if parse_selftest_url(url).is_some() => "matched",
        Some(_) => "foreign",
        None => "empty",
    }
}

/// Shared pull-diagnostic state between the pull closure, the route
/// closure and the post-loop exhaustion line (all single-threaded WASM).
/// `thread_local!` like `PROBE_IN_FLIGHT` below — the async closures of
/// the pull engine stay capture-free (the `listener_wires_the_shared_pull_engine`
/// pin owns their shape).
struct PullDiag {
    tick: usize,
    routed: bool,
    last_class: &'static str,
    last_error: String,
}

thread_local! {
    static PULL_DIAG: RefCell<PullDiag> = const {
        RefCell::new(PullDiag {
            tick: 0,
            routed: false,
            last_class: "empty",
            last_error: String::new(),
        })
    };
}

/// Pull-recovery loop under test (uwuwu#1770). The WASM listener and the host
/// tests drive the same loop and the same URL filter; only the timer, the
/// bridge call and the routing action are supplied by the caller.
async fn run_pull_recovery<S, P, R>(ticks: usize, mut sleep: S, mut pull: P, mut route: R)
where
    S: AsyncFnMut(),
    P: AsyncFnMut() -> Option<String>,
    R: FnMut(String),
{
    for _ in 0..ticks {
        sleep().await;
        if let Some(url) = pull().await
            && parse_selftest_url(&url).is_some()
        {
            route(url);
            return;
        }
    }
}

/// Marker text for the JNI-resolve probe (uwuwu#2461). The native command
/// owns the payload grammar (`SecureAuthKv=ok ShareBuffer=ok|empty`, Err
/// `<Class>: <error>`); this formatter only wraps it into the marker line
/// the smoke script greps, verbatim on both arms.
fn jni_marker(result: &Result<String, String>) -> String {
    match result {
        Ok(payload) => format!("[selftest] jni ok: {payload}"),
        Err(e) => format!("[selftest] jni failed: {e}"),
    }
}

/// Marker text for a recognized probe image, shared by the WASM probe and the
/// host tests so the assertion covers the production message format.
fn ocr_marker(text: &str) -> String {
    if PROBE_EXPECTED_CHARS
        .iter()
        .any(|glyph| text.contains(*glyph))
    {
        format!("[selftest] ocr ok: {text}")
    } else {
        format!("[selftest] ocr failed: no expected glyph in {text:?}")
    }
}

// One probe at a time — a repeated deep link must not stack concurrent
// recognitions (the smoke script fires the link once, but a stray second
// fire during a slow first run would double-report markers). A doc comment
// here would be an `unused doc comment` — thread_local! does not propagate
// outer docs (the share-intake precedent).
thread_local! {
    static PROBE_IN_FLIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Parses a deep-link URL into the selftest probe it requests.
/// `None` for everything else — coexists with the shortcut/oauth listeners
/// on the same `deep-link://new-url` channel without touching their parsing.
fn parse_selftest_url(url: &str) -> Option<SelftestKind> {
    match url.trim_end_matches(['/', '?', '&']) {
        SELFTEST_OCR_URL => Some(SelftestKind::Ocr),
        _ => None,
    }
}

/// The probes the smoke script can request.
#[derive(Debug, PartialEq, Eq)]
enum SelftestKind {
    /// `vision_recognize_text` on the fixed probe image.
    Ocr,
}

/// Starts the selftest deep-link listener (cold-start poll + warm events,
/// the `shortcut_links` pattern). Android-only: returns early elsewhere.
pub fn start_selftest_listener() {
    if !is_tauri() || platform_name() != "android" {
        return;
    }

    info!("[selftest-diag] mounted: pull budget {PULL_TICKS} ticks");

    // Pull-recovery poll (see PULL_TICK_MS): replaces the old one-shot
    // cold-start poll — the URL can land (and the push can stall) at any
    // point of the smoke budget, not only before the listener mounts.
    // Stops on the first routed selftest URL; the pushed-event listener
    // below keeps its own path.
    PULL_DIAG.with(|diag| {
        let mut state = diag.borrow_mut();
        state.tick = 0;
        state.routed = false;
        state.last_class = "empty";
        state.last_error.clear();
    });
    leptos::task::spawn_local(async move {
        run_pull_recovery(
            PULL_TICKS,
            || async {
                TimeoutFuture::new(PULL_TICK_MS).await;
            },
            || async {
                let tick = PULL_DIAG.with(|diag| {
                    let mut state = diag.borrow_mut();
                    state.tick += 1;
                    state.tick
                });
                match invoke_with_args("get_current_deep_link", &JsValue::UNDEFINED).await {
                    Ok(value) => {
                        let url = value.as_string();
                        let class = pull_class(url.as_deref());
                        PULL_DIAG.with(|diag| {
                            let mut state = diag.borrow_mut();
                            state.last_class = class;
                            state.last_error.clear();
                        });
                        if class == "matched" {
                            info!("[selftest-diag] pull matched tick={tick}");
                        } else if tick % PULL_HEARTBEAT_EVERY == 0 {
                            info!("[selftest-diag] pull heartbeat tick={tick} class={class}");
                        }
                        url
                    },
                    Err(e) => {
                        PULL_DIAG.with(|diag| {
                            let mut state = diag.borrow_mut();
                            state.last_class = "err";
                            state.last_error = e.clone();
                        });
                        if tick % PULL_HEARTBEAT_EVERY == 0 {
                            info!("[selftest-diag] pull heartbeat tick={tick} class=err error={e}");
                        }
                        None
                    },
                }
            },
            |url| {
                PULL_DIAG.with(|diag| diag.borrow_mut().routed = true);
                route_selftest(&url)
            },
        )
        .await;
        PULL_DIAG.with(|diag| {
            let state = diag.borrow();
            if !state.routed {
                info!(
                    "[selftest-diag] pull exhausted ticks={} class={} error={}",
                    state.tick, state.last_class, state.last_error
                );
            }
        });
    });

    let Some(listen) = event_listen_fn() else {
        return;
    };
    let callback = wasm_bindgen::closure::Closure::wrap(Box::new(move |event: JsValue| {
        if let Some(url) = crate::core::tauri::deep_link_url_from_event(&event) {
            route_selftest(&url);
        }
    }) as Box<dyn Fn(JsValue)>);
    if let Some(callback_ptr) = callback.as_ref().dyn_ref::<js_sys::Function>() {
        let _ = listen.call3(
            &JsValue::UNDEFINED,
            &JsValue::from_str("deep-link://new-url"),
            callback_ptr,
            &JsValue::UNDEFINED,
        );
    }
    callback.forget();
}

fn route_selftest(url: &str) {
    let Some(kind) = parse_selftest_url(url) else {
        return;
    };
    info!("[selftest-diag] route: selftest deep link accepted");
    if PROBE_IN_FLIGHT.with(|slot| slot.replace(true)) {
        info!("[selftest-diag] route: probe already in flight, ignoring repeated deep link");
        return;
    }
    leptos::task::spawn_local(async move {
        match kind {
            SelftestKind::Ocr => run_probes().await,
        }
        PROBE_IN_FLIGHT.with(|slot| slot.set(false));
    });
}

/// The selftest link runs the full probe queue (uwuwu#2461): OCR first
/// (the original #854 probe), then the JNI-resolve probe. The queue rides
/// the one existing `origa://selftest-ocr` link on purpose — pull-recovery
/// stops at the first routed selftest URL, so a second link would land on
/// the stalling push channel. Each probe reports independently: a dead
/// OCR must not silence the JNI marker and vice versa.
async fn run_probes() {
    run_ocr_probe().await;
    run_jni_probe().await;
}

/// OCR probe: recognize the fixed image through the device-ai plugin and
/// report the outcome via the logcat bridge. Every path reports — the smoke
/// script fails on a missing marker, so silence is never an outcome.
async fn run_ocr_probe() {
    info!("[selftest-diag] ocr probe entered");
    match device_ai::recognize_text(PROBE_IMAGE_B64).await {
        Ok(result) => {
            info!("[selftest-diag] ocr probe outcome: ok");
            report(&ocr_marker(&result.text));
        },
        Err(e) => {
            info!("[selftest-diag] ocr probe outcome: failed: {e}");
            report(&format!("[selftest] ocr failed: {e}"));
        },
    }
}

/// JNI-resolve probe (uwuwu#2461): the native command resolves
/// `SecureAuthKv` and `ShareBuffer` through the same Rust-side resolve
/// functions the product uses (3-arg `Class.forName` via the app
/// classloader — the #1903 contract) and returns the payload; this side
/// only wraps it into the marker line. A non-string reply is a broken
/// bridge, reported as a failed marker rather than an ok with empty
/// payload.
async fn run_jni_probe() {
    info!("[selftest-diag] jni probe entered");
    let result = match invoke_jni_probe_with_timeout().await {
        Ok(value) => value
            .as_string()
            .ok_or_else(|| "jni_selftest_probe returned a non-string payload".to_string()),
        Err(e) => Err(e),
    };
    match &result {
        Ok(_) => info!("[selftest-diag] jni probe outcome: ok"),
        Err(e) => info!("[selftest-diag] jni probe outcome: failed: {e}"),
    }
    report(&jni_marker(&result));
}

/// Bound for the JNI probe (uwuwu#2869): without it a hung native call
/// silences the probe queue forever — the smoke script then reports a
/// bare deadline miss instead of a named failure.
const JNI_PROBE_TIMEOUT: Duration = Duration::from_secs(20);

/// Sentinel the timeout promise resolves with; distinct from any payload
/// the native probe can return (its grammar is `SecureAuthKv=ok …`).
const JNI_TIMEOUT_SENTINEL: &str = "__selftest_jni_timeout__";

/// Invokes the JNI probe raced against [`JNI_PROBE_TIMEOUT`], built
/// locally on the public `invoke_promise` point (the private race helpers
/// of `device_ai::invoke` are that contour's own; this module names its
/// timeout instead of borrowing theirs silently).
async fn invoke_jni_probe_with_timeout() -> Result<JsValue, String> {
    let promise = invoke_promise(CMD_JNI_PROBE, &JsValue::UNDEFINED)?;
    let raced = js_sys::Promise::race(&js_sys::Array::of2(&promise, &make_jni_timeout_promise()));
    let settled = JsFuture::from(raced)
        .await
        .map_err(|e| format!("jni probe rejected: {e:?}"))?;
    if settled.as_string().as_deref() == Some(JNI_TIMEOUT_SENTINEL) {
        return Err(format!("jni probe timed out after {JNI_PROBE_TIMEOUT:?}"));
    }
    Ok(settled)
}

fn make_jni_timeout_promise() -> js_sys::Promise {
    js_sys::Promise::new(&mut |resolve, _reject| {
        let resolve_fn = resolve.clone();
        gloo_timers::callback::Timeout::new(JNI_PROBE_TIMEOUT.as_millis() as u32, move || {
            let _ = resolve_fn.unchecked_ref::<js_sys::Function>().call1(
                &JsValue::UNDEFINED,
                &JsValue::from_str(JNI_TIMEOUT_SENTINEL),
            );
        })
        .forget();
    })
}

/// Fires a marker through the native logcat bridge. Best-effort: a failed
/// invoke is logged, never fatal (the smoke script times out on silence).
///
/// The Tauri v2 IPC contract expects a JSON object of named argument keys —
/// a bare JS string deserialises into no arguments at all (`Value::String`
/// has no `message` key), the command rejects with
/// "missing required key message", and the marker never reaches logcat.
/// Same convention as every other call site (`read_share_file`,
/// `pick_and_read_file`): named keys on a `js_sys::Object`.
/// Classifies a formed marker for the console diag line. The marker text
/// itself must never reach the console channel (code-review High,
/// uwuwu#2869 round 2): it carries the grep-able `[selftest] ocr ok`
/// literal the smoke script accepts, so echoing it would satisfy the
/// marker grep even with the IPC bridge dead — a false green. Kind and
/// outcome suffice to prove the marker was formed.
fn marker_kind_outcome(marker: &str) -> (&'static str, &'static str) {
    if marker.starts_with("[selftest] ocr ok") {
        ("ocr", "ok")
    } else if marker.starts_with("[selftest] ocr failed") {
        ("ocr", "failed")
    } else if marker.starts_with("[selftest] jni ok") {
        ("jni", "ok")
    } else if marker.starts_with("[selftest] jni failed") {
        ("jni", "failed")
    } else {
        ("unknown", "unknown")
    }
}

fn report(marker: &str) {
    // INFO on purpose (uwuwu#2869): the console line proves a marker was
    // formed even when the IPC bridge below is the dead stage — kind and
    // outcome only, never the marker text (see `marker_kind_outcome`).
    let (kind, outcome) = marker_kind_outcome(marker);
    info!("[selftest-diag] reporting marker kind={kind} outcome={outcome}");
    let args = js_sys::Object::new();
    if js_sys::Reflect::set(
        &args,
        &JsValue::from_str("message"),
        &JsValue::from_str(marker),
    )
    .is_err()
    {
        info!(
            "[selftest-diag] reporting marker kind={kind} outcome={outcome} dropped, failed to build args"
        );
        return;
    }
    leptos::task::spawn_local(async move {
        if let Err(e) = invoke_with_args(CMD_SELFTEST_MARKER, &args.into()).await {
            info!("[selftest-diag] marker invoke failed kind={kind}: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// The pull-recovery poll must outlive the smoke script's selftest
    /// budget with margin (uwuwu#2869): the poll clock starts at mount,
    /// the script clock at the deep-link fire, so equality lets the poll
    /// give up first. Budget 120 s + 30 s margin = 150 s minimum.
    #[test]
    fn pull_poll_covers_the_smoke_budget() {
        assert!(
            PULL_TICKS as u32 * PULL_TICK_MS >= 150_000,
            "poll lifetime {} ms must cover the 120 s smoke budget plus 30 s margin",
            PULL_TICKS as u32 * PULL_TICK_MS
        );
    }

    /// Stage diagnostics contract (uwuwu#2869): every production log point
    /// in this module is an INFO `[selftest-diag]` line — the release
    /// subscriber filters `debug!` out entirely, and INFO reaches logcat
    /// via the `Tauri/Console` console layer, independent of the
    /// `selftest_marker` IPC bridge. No `debug!` may remain in production
    /// code here; each stage (mounted / heartbeat / matched / exhausted /
    /// route / probe entry+outcome / marker report) carries the prefix.
    #[test]
    fn selftest_diag_points_are_info_not_debug() {
        let source = include_str!("selftest.rs");
        let production = source
            .split_once("#[cfg(test)]\nmod tests")
            .map(|(head, _)| head)
            .expect("production part of selftest.rs must be extractable");
        // Every stage must be emitted through `info!(` itself — a bare
        // prefix anywhere (a string literal, a comment, a `trace!` call)
        // does not satisfy the contract: the release subscriber drops
        // TRACE/DEBUG exactly like the stages this pin exists to keep
        // visible in CI (code-review mutant probe, uwuwu#2869 round 2).
        assert!(
            !production.contains("debug!") && !production.contains("trace!"),
            "selftest production code must not log through debug!/trace! — the release \
             subscriber drops them, so the stage would be invisible in CI"
        );
        // Whitespace-squashed copy: `cargo fmt` may put the format literal
        // on the line after `info!(`, which must not matter — what matters
        // is that the macro in front of the stage prefix is `info!`.
        let squashed: String = production.chars().filter(|c| !c.is_whitespace()).collect();
        for stage in [
            "mounted",
            "pull heartbeat",
            "pull matched",
            "pull exhausted",
            "route",
            "ocr probe",
            "jni probe",
            "reporting marker",
        ] {
            let needle: String = format!("info!(\"[selftest-diag] {stage}")
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            assert!(
                squashed.contains(&needle),
                "diag stage `{stage}` must be emitted via an info!-level line, \
                 not a bare prefix or a lower level"
            );
        }
        // No diag line may interpolate the raw marker text or the raw URL
        // (code-review High/Low, uwuwu#2869 round 2): the marker carries
        // the grep-able `[selftest] ocr ok` literal the smoke script
        // accepts, so echoing it into the console channel would satisfy
        // the marker grep with the bridge dead; the URL carries oauth
        // secrets in the query. Classification (pull_class / kind+outcome)
        // only — checked mechanically on every `info!(` statement.
        let mut statements = 0;
        let mut rest = production;
        while let Some((_, tail)) = rest.split_once("info!(") {
            let end = tail.find(");").expect("info! statement must be terminated");
            let statement = &tail[..end];
            statements += 1;
            for forbidden in ["{marker}", "{url}"] {
                assert!(
                    !statement.contains(forbidden),
                    "diag line interpolates `{forbidden}` — marker literals and raw \
                     URLs must never reach the console channel; statement: {statement}"
                );
            }
            rest = &tail[end..];
        }
        assert!(
            statements >= 8,
            "expected at least the eight stage diag lines, found {statements}"
        );
        assert!(
            production.contains("pull_class"),
            "pull diagnostics must classify via pull_class, never the raw URL"
        );
    }

    /// JNI probe timeout contract (uwuwu#2869): the probe races the native
    /// call against a 20 s timeout built locally on the public
    /// `invoke_promise` point; expiry surfaces as the existing
    /// `[selftest] jni failed:` marker instead of silence.
    #[test]
    fn jni_probe_is_bounded_by_a_local_timeout() {
        let source = include_str!("selftest.rs");
        let production = source
            .split_once("#[cfg(test)]\nmod tests")
            .map(|(head, _)| head)
            .expect("production part of selftest.rs must be extractable");
        assert!(
            production.contains("invoke_promise(CMD_JNI_PROBE"),
            "the JNI probe must race the public invoke_promise point"
        );
        assert!(
            production.contains("JNI_PROBE_TIMEOUT") && production.contains("from_secs(20)"),
            "the JNI probe timeout must be named and pinned to 20 s"
        );
        // The mechanism itself, not just its names (code-review mutant
        // probe, uwuwu#2869 round 2): deleting the `Promise::race` call
        // must turn this pin red.
        assert!(
            production.contains(
                "js_sys::Promise::race(&js_sys::Array::of2(&promise, &make_jni_timeout_promise()))"
            ),
            "the JNI probe promise must be raced against the timeout promise"
        );
        assert!(
            production.contains("settled.as_string().as_deref() == Some(JNI_TIMEOUT_SENTINEL)"),
            "timeout expiry must be detected via the sentinel comparison"
        );
        assert!(
            production.contains("jni probe timed out after"),
            "timeout expiry must surface as a named failure, not silence"
        );
    }

    /// The probe asset is embedded in the source file, and a silently
    /// truncated base64 decodes into a PNG whose data chunk fails the CRC —
    /// BitmapFactory on Android then rejects the image with INVALID_IMAGE
    /// and the smoke job fails on the `ocr failed` marker. Pin the full
    /// integrity the same way the wire contracts are pinned: decode, walk
    /// the chunk list, verify every CRC, require a zero-length IEND end.
    #[test]
    fn probe_image_is_a_complete_png() {
        use base64::Engine;

        fn crc32(data: &[u8]) -> u32 {
            !data.iter().fold(0xFFFF_FFFFu32, |acc, &byte| {
                (0..8).fold(acc ^ u32::from(byte), |acc, _| {
                    if acc & 1 != 0 {
                        (acc >> 1) ^ 0xEDB8_8320
                    } else {
                        acc >> 1
                    }
                })
            })
        }

        let raw = base64::engine::general_purpose::STANDARD
            .decode(PROBE_IMAGE_B64)
            .expect("probe image base64 must decode");
        assert!(
            raw.starts_with(b"\x89PNG\r\n\x1a\n"),
            "probe image must be a PNG"
        );

        let mut pos = 8;
        loop {
            assert!(
                pos + 12 <= raw.len(),
                "truncated PNG: chunk header at {pos} runs past the end"
            );
            let len = u32::from_be_bytes(raw[pos..pos + 4].try_into().unwrap()) as usize;
            let chunk_type = &raw[pos + 4..pos + 8];
            let crc_stored =
                u32::from_be_bytes(raw[pos + 8 + len..pos + 12 + len].try_into().unwrap());
            let crc_calc = crc32(&raw[pos + 4..pos + 8 + len]);
            assert_eq!(crc_stored, crc_calc, "chunk {chunk_type:?} CRC mismatch");
            pos += 12 + len;
            if chunk_type == b"IEND" {
                assert_eq!(len, 0, "IEND must be zero-length");
                assert_eq!(pos, raw.len(), "IEND must be the last chunk");
                break;
            }
        }
    }

    /// JNI marker format (uwuwu#2461): native owns the payload grammar,
    /// the frontend wraps it verbatim — both arms pinned here, the smoke
    /// script's grep lines are pinned in `host_tests` below.
    #[test]
    fn jni_marker_wraps_the_native_payload_verbatim() {
        assert_eq!(
            jni_marker(&Ok("SecureAuthKv=ok ShareBuffer=empty".to_string())),
            "[selftest] jni ok: SecureAuthKv=ok ShareBuffer=empty"
        );
        assert_eq!(
            jni_marker(&Ok("SecureAuthKv=ok ShareBuffer=ok".to_string())),
            "[selftest] jni ok: SecureAuthKv=ok ShareBuffer=ok"
        );
        assert_eq!(
            jni_marker(&Err("SecureAuthKv: boom".to_string())),
            "[selftest] jni failed: SecureAuthKv: boom"
        );
    }

    /// Deep-link routing table: the smoke script's URL resolves, every
    /// neighbour (shortcut/oauth/prefix/suffix variants) stays untouched.
    #[rstest]
    #[case::exact_ocr(SELFTEST_OCR_URL, Some(SelftestKind::Ocr))]
    #[case::trailing_slash("origa://selftest-ocr/", Some(SelftestKind::Ocr))]
    #[case::shortcut_add("origa://add?source=camera", None)]
    #[case::oauth("origa://auth/callback?code=x", None)]
    #[case::prefix_variant("origa://selftest-ocrx", None)]
    #[case::other_selftest("origa://selftest-share", None)]
    #[case::unknown("origa://unknown", None)]
    #[case::empty("", None)]
    fn selftest_url_routing(#[case] url: &str, #[case] expected: Option<SelftestKind>) {
        assert_eq!(parse_selftest_url(url), expected);
    }
}

/// Host contour for the two behavior pins moved out of the browser suite
/// (uwuwu#1770). The poll loop, URL filter and marker format are production
/// code above. The WebView bridge, OCR result and the routing action are
/// scripted here: these tests pin the engine, not the JS listener wrapper.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod host_tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::Duration;

    /// Tick count inherited from the WASM pin's `wait_for_marker(70)`;
    /// host ticks yield to the executor instead of sleeping 100 ms each.
    const MARKER_WAIT_TICKS: usize = 70;

    struct ScriptedBridge {
        pulls: Rc<Cell<usize>>,
        urls: Vec<String>,
        markers: Rc<RefCell<Vec<String>>>,
    }

    impl ScriptedBridge {
        fn new(urls: &[&str]) -> Self {
            Self {
                pulls: Rc::new(Cell::new(0)),
                urls: urls.iter().map(|url| (*url).to_string()).collect(),
                markers: Rc::new(RefCell::new(Vec::new())),
            }
        }

        async fn tick(&self) {
            tokio::time::sleep(Duration::from_millis(0)).await;
        }

        async fn pull(&self) -> Option<String> {
            let index = self.pulls.get();
            self.pulls.set(index + 1);
            self.urls.get(index).cloned()
        }

        fn route(&self, _url: String) {
            // Only selftest URLs reach `route` (the engine filters them).
            // The OCR result is scripted; the message format is production.
            self.markers.borrow_mut().push(ocr_marker("日本語"));
        }
    }

    #[tokio::test]
    async fn late_selftest_link_is_recovered_by_the_pull_poll() {
        let bridge = ScriptedBridge::new(&["", SELFTEST_OCR_URL]);
        run_pull_recovery(
            MARKER_WAIT_TICKS,
            || bridge.tick(),
            || bridge.pull(),
            |url| bridge.route(url),
        )
        .await;
        assert!(
            bridge.pulls.get() >= 2,
            "a one-shot cold poll cannot see a link that lands after mount"
        );
        let markers = bridge.markers.borrow();
        assert!(
            markers
                .iter()
                .any(|marker| marker.contains("[selftest] ocr ok")),
            "the late selftest URL must be routed through the pull engine; got {markers:?}"
        );
    }

    #[tokio::test]
    async fn polled_foreign_deep_link_is_never_routed_to_the_selftest_probe() {
        let bridge = ScriptedBridge::new(&["origa://auth/callback?code=x"]);
        run_pull_recovery(
            2,
            || bridge.tick(),
            || bridge.pull(),
            |url| bridge.route(url),
        )
        .await;
        assert_eq!(
            bridge.pulls.get(),
            2,
            "the poll must keep ticking across the warm-delivery window"
        );
        assert!(
            bridge.markers.borrow().is_empty(),
            "only selftest URLs may be routed; got {:?}",
            bridge.markers
        );
    }

    #[tokio::test]
    async fn pull_engine_stops_at_the_first_selftest_url() {
        let bridge = ScriptedBridge::new(&[SELFTEST_OCR_URL, SELFTEST_OCR_URL]);
        run_pull_recovery(
            5,
            || bridge.tick(),
            || bridge.pull(),
            |url| bridge.route(url),
        )
        .await;
        assert_eq!(
            bridge.pulls.get(),
            1,
            "a recovered selftest URL must end the poll"
        );
        assert_eq!(bridge.markers.borrow().len(), 1);
    }

    #[tokio::test]
    async fn pull_engine_exhausts_the_budget_when_no_link_arrives() {
        let bridge = ScriptedBridge::new(&[]);
        run_pull_recovery(
            3,
            || bridge.tick(),
            || bridge.pull(),
            |url| bridge.route(url),
        )
        .await;
        assert_eq!(
            bridge.pulls.get(),
            3,
            "a bounded poll must tick the whole budget, not stop after one miss"
        );
        assert!(bridge.markers.borrow().is_empty());
    }

    #[test]
    fn ocr_marker_matches_the_smoke_script_contract() {
        assert_eq!(ocr_marker("日本語"), "[selftest] ocr ok: 日本語");
        // One glyph is enough — recognizers segment the probe differently.
        assert_eq!(ocr_marker("語"), "[selftest] ocr ok: 語");
        assert_eq!(ocr_marker("日 本 語"), "[selftest] ocr ok: 日 本 語");
        assert_eq!(
            ocr_marker("no glyphs here"),
            "[selftest] ocr failed: no expected glyph in \"no glyphs here\""
        );

        // The two marker lines of the smoke script are pinned verbatim on
        // purpose — a rewrite of either line must update this pin too.
        let smoke = include_str!("../../../tauri/scripts/android_smoke.sh");
        assert!(
            smoke.contains(r#"grep -E 'origa *: \[selftest\] ocr'"#),
            "verbatim pin: the smoke script's grep line changed; re-check the marker contract and update this pin"
        );
        assert!(
            smoke.contains(r#"*"[selftest] ocr ok"*)"#),
            "verbatim pin: the smoke script's success pattern changed; re-check the marker contract and update this pin"
        );
    }

    /// JNI marker contract (uwuwu#2461): the frontend wraps the native
    /// payload into `[selftest] jni ok:` / `failed:` lines and the smoke
    /// script greps both verbs — pin the script's lines verbatim the same
    /// way the OCR pair is pinned above.
    #[test]
    fn jni_marker_matches_the_smoke_script_contract() {
        let smoke = include_str!("../../../tauri/scripts/android_smoke.sh");
        assert!(
            smoke.contains(r#"grep -E 'origa *: \[selftest\] jni'"#),
            "verbatim pin: the smoke script's jni grep line changed; re-check the marker contract and update this pin"
        );
        assert!(
            smoke.contains(r#"*"[selftest] jni ok"*)"#),
            "verbatim pin: the smoke script's jni success pattern changed; re-check the marker contract and update this pin"
        );
        assert!(
            smoke.contains(r#"*"[selftest] jni failed"*)"#),
            "verbatim pin: the smoke script's jni fail-fast pattern changed; re-check the marker contract and update this pin"
        );
    }

    /// Structural pin for the JS wrapper: the host tests above exercise the
    /// engine, so they would stay green if `start_selftest_listener` were
    /// changed back to a one-shot pull. Keep the wrapper->engine wiring
    /// explicit; the bridge itself remains covered by the Android smoke job.
    #[test]
    fn listener_wires_the_shared_pull_engine() {
        let source = include_str!("selftest.rs");
        let wrapper = source
            .split_once("pub fn start_selftest_listener()")
            .map(|(_, rest)| rest)
            .and_then(|rest| rest.split_once("let Some(listen) = event_listen_fn()"))
            .map(|(head, _)| head)
            .expect("listener body must be present");
        assert!(
            wrapper.contains("run_pull_recovery("),
            "the production listener must drive the shared pull engine"
        );
        let budget = wrapper
            .split_once("run_pull_recovery(")
            .and_then(|(_, rest)| rest.split_once(','))
            .map(|(arg, _)| arg.trim())
            .expect("the listener must pass a poll budget to the engine");
        assert_eq!(
            budget, "PULL_TICKS",
            "the production listener must pass the full poll budget"
        );
        assert!(
            wrapper.contains("invoke_with_args(\"get_current_deep_link\""),
            "the listener must pull the link from the native bridge"
        );
        assert!(
            wrapper.contains("route_selftest(&url)"),
            "the production listener must route recovered URLs"
        );
        assert!(
            !wrapper.contains("for _ in 0.."),
            "the listener wrapper must not run its own poll loop; the shared engine owns it"
        );
    }
}
