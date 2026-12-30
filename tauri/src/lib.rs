mod auth_store;
// Secure auth KV backends (uwuwu#1903): AndroidKeyStore (Kotlin
// SecureAuthKv over JNI) and iOS Keychain FFI. Desktop keeps the plugin
// store backend in auth_store itself.
#[cfg(target_os = "android")]
mod secure_kv_android;
#[cfg(target_os = "ios")]
mod secure_kv_ios;
// Anonymous installation identifier for Sentry release-health sessions
// (see the ADR-036 addendum). Plain std::fs helpers — no AppHandle — so
// the module stays unit-testable.
mod install_id;
// Android JNI context ownership: this module captures the JavaVM in
// `JNI_OnLoad` and guards the `ndk-context` publication. Under tao >= 0.37
// the tao glue publishes in `ndk_glue::onCreate`; `ensure_initialized()`
// (called first in `run()`) is the fallback for glue that does not publish.
// Nothing may publish at library load: a second publication aborts. See
// ADR-063 and the module header.
#[cfg(target_os = "android")]
mod android_context;
// device-ai native file-based speech recognition. macOS-only — the device-ai
// Rust backend is compiled in only on macOS/iOS/Android (see tauri/Cargo.toml)
// and the speech-recognize backend is implemented for macOS. The
// `disable-device-ai` feature is a compile-time kill-switch that drops the
// command too, so flipping the switch cannot leave a dangling registered
// handler. On other targets the command is absent and the frontend falls
// back to Whisper WASM.
#[cfg(all(target_os = "macos", not(feature = "disable-device-ai")))]
mod device_ai_commands;
mod file_commands;
// Pure per-platform routing contracts (update policy, store review,
// share-intent mirror): cfg!() converts to the enum exactly once here, and
// rstest tables pin every platform's decision on any host CI runner
// (task 20261104060604, GH #854).
mod platform_routing;
mod share_intake;
// Auto-updater is Windows/Linux-only and is additionally compiled OUT of
// app-store builds (`ORIGA_APP_STORE=1`): Microsoft Store policy 10.2.5
// (and Mac App Store 2.4.5(vii)) forbid self-update outside the respective
// store. macOS App Store handles updates itself, and non-App-Store macOS
// builds are intentionally excluded too — the updater endpoint
// (GitHub Releases) would conflict with App Store distribution.
#[cfg(all(any(windows, target_os = "linux"), not(app_store)))]
mod updater_commands;
// In-app store review prompt (SKStoreReviewController on Apple platforms,
// no-op elsewhere). Registered unconditionally — the WASM gate invokes it
// on every platform and keys its cooldown off the `false` return. ADR-062.
mod store_review;

use auth_store::{auth_store_delete, auth_store_get, auth_store_set};
// `Manager` consumers: single-instance focus (Windows/Linux). Apple paths
// register no plugin state and use local imports, so the import stays out
// of macOS and iOS builds.
use store_review::request_app_review;
// TTS probe-guard consumers (Windows/Linux): the decision table lives in
// platform_routing; Apple/mobile builds register the plugin unconditionally.
#[cfg(any(windows, target_os = "linux"))]
use platform_routing::{HostPlatform, TtsRegistration, tts_registration};
#[cfg(any(windows, target_os = "linux"))]
use tauri::Manager;
use tauri::{Emitter, Listener};
use tauri_plugin_deep_link::DeepLinkExt;
#[cfg(all(any(windows, target_os = "linux"), not(app_store)))]
use updater_commands::{PendingUpdate, check_for_update, install_update};

/// Reports whether the binary is an app-store distribution (`ORIGA_APP_STORE=1`
/// at compile time: Microsoft Store MSIX or Mac App Store). The frontend
/// queries this to hide self-update UI — store policy 10.2.5 / 2.4.5(vii)
/// forbid updating outside the respective store, and in store builds the
/// updater commands below are not even registered. Registered unconditionally
/// so the WASM side can query it in every build flavor.
#[tauri::command]
fn is_store_build() -> bool {
    cfg!(app_store)
}

// CI selftest marker bridge: the Android smoke script's logcat channel
// (task 20261104060604, GH #854). Registered unconditionally like
// `request_app_review`.
mod selftest_marker;
// Log-safe summaries for the deep-link handler below: raw payloads/URLs
// carry OAuth codes (`origa://auth/callback?code=…`) into Sentry Logs and
// logcat, so every handler log line goes through this reducer (uwuwu#2293).
mod deep_link_log;

/// Returns the deep-link URL that launched (or last targeted) the current
/// Activity. The frontend polls this on mount because the `deep-link://new-url`
/// event fires only on warm `onNewIntent`; see ADR-010 for the Android lifecycle.
#[tauri::command]
fn get_current_deep_link(app: tauri::AppHandle) -> Option<String> {
    match app.deep_link().get_current() {
        Ok(Some(urls)) => {
            let first = urls.first().map(|url| url.to_string());
            note_get_current_pull(first.as_deref());
            first
        },
        Ok(None) => {
            note_get_current_pull(None);
            None
        },
        Err(e) => {
            GET_CURRENT_PULL_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            emit_get_current_pull_log(&format!("[deep-link] get_current pull error: {e:?}"));
            tracing::warn!("[deep-link] get_current error: {:?}", e);
            None
        },
    }
}

/// Throttle state for the pull diagnostic below (uwuwu#2869): the command
/// is polled by the selftest listener every 1.5 s and by product
/// consumers (shortcut/oauth), so the log line is emitted only on a
/// value change (`Some`), every 20th call (`None`), and always on error.
static GET_CURRENT_PULL_CALLS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
static GET_CURRENT_PULL_LAST_SUMMARY: std::sync::Mutex<Option<String>> =
    std::sync::Mutex::new(None);

fn note_get_current_pull(result: Option<&str>) {
    let call = GET_CURRENT_PULL_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let (should_log, description) = match result {
        Some(url) => {
            let summary = deep_link_log::summarize_url(url);
            let changed = {
                let mut last = GET_CURRENT_PULL_LAST_SUMMARY
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let changed = last.as_deref() != Some(summary.as_str());
                if changed {
                    *last = Some(summary.clone());
                }
                changed
            };
            (changed, summary)
        },
        None => (call % 20 == 0, deep_link_log::summarize_url("")),
    };
    if should_log {
        emit_get_current_pull_log(&format!("[deep-link] get_current pull: {description}"));
    }
}

fn emit_get_current_pull_log(line: &str) {
    #[cfg(target_os = "android")]
    crate::android_context::logcat_info(line);
    #[cfg(not(target_os = "android"))]
    tracing::info!("{line}");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = rustls::crypto::ring::default_provider().install_default();

    // On Android, rustls-platform-verifier (pulled in via reqwest → sentry
    // transport) must be initialized with a JNI context before any TLS
    // handshake. Without this, the first HTTPS request panics with
    // "Expect rustls-platform-verifier to be initialized" and aborts the
    // process. Under tao >= 0.37 the JavaVM/Application are published into
    // `ndk-context` by the tao glue in `ndk_glue::onCreate`; `JNI_OnLoad`
    // only captures the JavaVM (see `android_context`, ADR-063). This call
    // is the fallback for glue that does not publish: it publishes only
    // when a probe shows nobody has, and the verifier init below reads from
    // that publication.
    #[cfg(target_os = "android")]
    android_context::ensure_initialized();

    // Must happen BEFORE `init_sentry()`: the Sentry transport creates a
    // reqwest client that performs the first TLS handshake.
    #[cfg(target_os = "android")]
    init_platform_verifier_android();

    // Initialize Sentry AFTER the rustls crypto provider is installed: the
    // sentry transport uses `rustls-no-provider` and reuses this ring provider.
    // The guard must outlive `tauri::Builder::run` — kept on the stack, dropped
    // only when `run()` returns (i.e. process exit). See ADR-036.
    // 1. Initialize Sentry FIRST — it creates the global Hub that the
    //    sentry-tracing layers rely on to dispatch events/logs/breadcrumbs.
    //    The tracing subscriber (step 2) must be registered AFTER the Hub
    //    exists, otherwise tracing events fire into a void.
    let _sentry_guard = init_sentry();

    // 2. Register the tracing subscriber with the Sentry layers. They route
    //    `tracing::error!` → Sentry events, `tracing::warn!/info!` →
    //    breadcrumbs, and INFO-and-above → structured logs — instead of
    //    silently dropping them.
    init_tracing();

    let builder = register_plugins(tauri::Builder::default());

    let built = builder
        .invoke_handler(tauri::generate_handler![
            get_current_deep_link,
            auth_store_get,
            auth_store_set,
            auth_store_delete,
            is_store_build,
            request_app_review,
            #[cfg(all(any(windows, target_os = "linux"), not(app_store)))]
            check_for_update,
            #[cfg(all(any(windows, target_os = "linux"), not(app_store)))]
            install_update,
            #[cfg(all(target_os = "macos", not(feature = "disable-device-ai")))]
            device_ai_commands::device_ai_recognize_file,
            file_commands::pick_and_read_file,
            share_intake::get_pending_share,
            share_intake::share_listener_ready,
            share_intake::read_share_file,
            share_intake::delete_share_file,
            selftest_marker::selftest_marker,
            selftest_marker::jni_selftest_probe
        ])
        .setup(|app| setup_app(app))
        .build(tauri::generate_context!());
    // Without the app there is nothing to run: log the cause and exit with
    // a failure code instead of unwinding on the entry point.
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            tracing::error!(error = %error, "error while building tauri application");
            std::process::exit(1);
        },
    };

    deliver_cold_start_shares(&app);

    app.run(on_run_event);
}

/// Registers every tauri plugin on the builder, with each block keeping its
/// original platform cfg gating and policy comments.
fn register_plugins(mut builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    // Single-instance focus-on-launch is Windows/Linux-only and STAYS in
    // app-store builds: under MSIX the OS delivers `origa://` protocol
    // activations to an already-running instance through this plugin.
    #[cfg(any(windows, target_os = "linux"))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            tracing::info!("[deep-link] single-instance activated (app was already running)");
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            } else {
                tracing::warn!("[deep-link] single-instance activation without a main window");
            }
            // File-association opens on a running instance arrive as argv
            // paths (deep-link URLs are filtered by the parser).
            share_intake::ingest_argv(app, &args);
        }));
    }

    // Auto-updater + process runner are Windows/Linux-only and compiled OUT
    // of app-store builds (see `mod updater_commands` above for the policy
    // references). The PendingUpdate state is only consumed by the gated
    // IPC commands, so it is gated with the same condition.
    #[cfg(all(any(windows, target_os = "linux"), not(app_store)))]
    {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
        builder = builder.plugin(tauri_plugin_process::init());
        builder = builder.manage(PendingUpdate::new());
    }

    #[cfg(mobile)]
    {
        builder = builder.plugin(tauri_plugin_haptics::init());
    }

    // Apple-only: ASWebAuthenticationSession for OAuth. The plugin wraps
    // Apple's native auth session so the browser returns to the app after the
    // OAuth redirect — required by App Review Guideline 4 (App Review rejected
    // default-browser sign-in on macOS). On iOS the custom-scheme `origa://`
    // is not registered in Info.plist by tauri-plugin-deep-link (its build.rs
    // removes CFBundleURLTypes for non-appLink schemes), so the session
    // intercepts the callback directly. On macOS the session does the same;
    // Android, Windows and Linux keep the opener + deep-link listener flow.
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        builder = builder.plugin(tauri_plugin_aswebauth::init());
    }

    builder = builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build());

    // tauri-plugin-tts eagerly connects to the speech engine in plugin init;
    // when that init fails the whole app dies with PluginInitialization
    // before any window appears (Linux: missing speech-dispatcher daemon,
    // ee1f4838; Windows: WinRT error — Sentry RUST-S, Win10 / 0.7.37).
    // Probe the exact same engine init first: when the engine is missing we
    // skip plugin registration and keep the app alive — the frontend already
    // degrades gracefully (plugin:tts|speak invoke rejects -> tracing::warn).
    // Which platforms probe (vs register unconditionally) is the pure
    // decision table `tts_registration` (ADR-086); the cfg gate below only
    // bounds the target-scoped `tts` dependency.
    #[cfg(any(windows, target_os = "linux"))]
    {
        match tts_registration(HostPlatform::current()) {
            TtsRegistration::ProbeRequired => match tts::Tts::default() {
                Ok(_probe_connection_dropped_here) => {
                    tracing::info!("[tts] speech engine available, registering tts plugin");
                    builder = builder.plugin(tauri_plugin_tts::init());
                },
                Err(e) => {
                    tracing::warn!(
                        "[tts] speech engine unavailable ({e}); TTS disabled, continuing without it"
                    );
                },
            },
            TtsRegistration::Always => builder = builder.plugin(tauri_plugin_tts::init()),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        builder = builder.plugin(tauri_plugin_tts::init());
    }

    // device-ai (native ASR/OCR/TTS) is primary on macOS/iOS/Android.
    // Excluded on Windows (upstream windows.rs does not compile against
    // windows 0.58) and Linux (no device-ai backend). See tauri/Cargo.toml.
    // The `disable-device-ai` feature is a compile-time kill-switch: it drops
    // the plugin entirely, forcing the fallback stack on every platform.
    #[cfg(all(
        any(target_os = "macos", target_os = "ios", target_os = "android"),
        not(feature = "disable-device-ai")
    ))]
    {
        builder = builder.plugin(tauri_plugin_device_ai_apis::init());
    }

    builder
}

/// The `setup` closure body: release-health session, the `deep-link://new-url`
/// listener, runtime scheme registration and the devtools notice.
fn setup_app(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    tracing::info!("[deep-link] setup started");

    start_release_health_session(app);

    let handle_for_event = app.handle().clone();

    app.listen("deep-link://new-url", move |event: tauri::Event| {
        let payload = event.payload();
        // Native-side receipt marker (ADR-063 bridge): tracing has no
        // logcat backend, and the smoke contour needs a logcat-visible
        // proof that the plugin's Kotlin channel event reached this
        // listener — it bisects a stalled warm deep link between the
        // Kotlin->Rust channel and the emit->WebView delivery (task
        // #1486).
        let payload_summary = deep_link_log::summarize_payload(payload);
        #[cfg(target_os = "android")]
        crate::android_context::logcat_info(&format!(
            "[deep-link] host received plugin channel event: {payload_summary}"
        ));
        tracing::info!(
            "[deep-link] received 'deep-link://new-url' event, payload: {}",
            payload_summary
        );

        if let Ok(urls) = serde_json::from_str::<Vec<String>>(payload) {
            tracing::info!("[deep-link] parsed {} url(s) from payload", urls.len());
            for url in &urls {
                tracing::info!(
                    "[deep-link] checking url: {}",
                    deep_link_log::summarize_url(url)
                );
                if url.starts_with("origa://") {
                    tracing::info!(
                        "[deep-link] emitting 'deep-link-received' with url: {}",
                        deep_link_log::summarize_url(url)
                    );
                    let _ = handle_for_event.emit("deep-link-received", url);
                }
            }
        } else {
            tracing::error!(
                "[deep-link] failed to parse payload as Vec<String> ({} bytes)",
                payload.len()
            );
        }
    });

    tracing::info!("[deep-link] listener for 'deep-link://new-url' registered");

    // Runtime scheme registration: Windows-only since uwuwu#1098 (owner
    // decision, variant В, sanctioned 24.11.2026). The plugin's register()
    // rewrites the system scheme default to the *running* binary's absolute
    // path on every launch — "last run wins" destabilized the origa://
    // handler on dev-active machines (debug builds from task worktrees
    // overwrote it; worktree removal left a dead handler → the OAuth browser
    // callback died outside the webview → login-page strand) and produced
    // the update-desktop-database-not-found error noise on machines without
    // desktop-file-utils (Sentry RUST-Z/RUST-F, uwuwu#1511). Linux relies on
    // the static registration of the bundled desktop entry
    // (MimeType=x-scheme-handler/origa in Origa.desktop); a raw dev build
    // registers a dev handler manually (see the Linux deep-link runbook).
    // On macOS the scheme is registered statically by the bundle
    // (MacOS-Info.plist CFBundleURLTypes) and register_all() always
    // returns Err(UnsupportedPlatform) — calling it there only
    // produced a false error on every launch.
    #[cfg(windows)]
    {
        match app.deep_link().register_all() {
            Ok(()) => {
                tracing::info!(
                    "[deep-link] register_all() succeeded — scheme 'origa://' is registered"
                );
            },
            Err(e) => {
                tracing::error!(
                    "[deep-link] register_all() FAILED: {:?} — deep links will NOT work!",
                    e
                );
            },
        }
    }

    tracing::info!("[deep-link] setup complete");

    // release-devtools feature enables the DevTools panel (F12 /
    // right-click → Inspect) but does NOT auto-open it. Opening the
    // panel at startup was annoying users on every launch.
    #[cfg(feature = "release-devtools")]
    {
        tracing::info!("[devtools] DevTools available (F12 / right-click → Inspect)");
    }

    Ok(())
}

/// The `app.run` event closure: file-association and reopened-file delivery
/// on mobile/Apple platforms (both cold and warm runs surface here as Opened
/// events). The underscore parameters keep the desktop builds warning-free
/// where the cfg-gated body compiles out.
fn on_run_event(_app_handle: &tauri::AppHandle, _event: tauri::RunEvent) {
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
    if let tauri::RunEvent::Opened { urls } = _event {
        for url in urls {
            // Deep-link URLs (origa://…) resolve to no file path and
            // are owned by the deep-link plugin; only files are ours.
            // Cold (listener not yet mounted): pending slot is the
            // reliable channel. Warm: emit only — a pending copy
            // would double-deliver on the next focus poll.
            if let Ok(path) = url.to_file_path() {
                if share_intake::is_listener_ready() {
                    share_intake::ingest_path(_app_handle, &path);
                } else {
                    share_intake::ingest_path_cold(_app_handle, &path);
                }
            }
        }
    }
}

/// Cold-start share delivery: file-association launches arrive before any
/// window exists, so pending collection happens pre-run and the frontend
/// picks it up via get_pending_share.
fn deliver_cold_start_shares(app: &tauri::App) {
    let handle = app.handle();
    share_intake::cleanup_stale_share_files(handle);
    // Cold start: argv file-association launches arrive before the
    // webview mounts its listener — the pending slot is the reliable
    // channel (emit alone returns Ok with no listener and is lost).
    let argv: Vec<String> = std::env::args().skip(1).collect();
    for path in share_intake::parse_shared_paths(&argv) {
        share_intake::ingest_path_cold(handle, &path);
    }
}

/// Starts the Sentry release-health session with the anonymous install id
/// (ADR-036 addendum).
///
/// The session is started manually — NOT via `auto_session_tracking` —
/// because a session created inside `sentry::init` captures `scope.user`
/// at creation time, before the install id is known; Release Health
/// "Users" would stay empty. Invariant: `set_user` strictly BEFORE
/// `start_session`, both on this main-thread hub that `sentry::init`
/// bound the client to. The `_sentry_guard` stays on the `run()` stack —
/// moving it closer to this call site would drop it early and break the
/// exit flush.
fn start_release_health_session(app: &tauri::App) {
    if sentry::Hub::current().client().is_none() {
        return;
    }

    use tauri::Manager;

    match app.path().app_data_dir() {
        Ok(data_dir) => {
            match install_id::read_or_create(&data_dir) {
                Some(install_id) => {
                    sentry::configure_scope(|scope| {
                        scope.set_user(Some(sentry::User {
                            id: Some(install_id.to_string()),
                            ..Default::default()
                        }));
                    });
                },
                None => {
                    tracing::warn!(
                        "[sentry] install id unavailable; session will carry no distinct_id"
                    );
                },
            }
            sentry::start_session();
            tracing::info!("[sentry] release-health session started");
        },
        Err(e) => {
            tracing::warn!(
                "[sentry] app_data_dir unavailable ({e}); starting session without install id"
            );
            sentry::start_session();
        },
    }
}

/// Register the tracing subscriber with a Sentry layer.
///
/// **Must be called AFTER `init_sentry()`** — the sentry-tracing layers
/// dispatch events through the global Hub created by `sentry::init`.
/// Registering the subscriber before the Hub exists causes tracing events
/// to fire into a void.
///
/// Routing (each layer carries the filter that reproduces the legacy
/// combined `layer()` behaviour deprecated in sentry-tracing 0.49.6;
/// the legacy layer also carried span capture, mirrored here by
/// `SpanLayer` — ADR-036 keeps performance tracing ON):
/// - spans → Sentry transactions/spans via `SpanLayer` at `INFO` and above
/// - `ERROR` → Sentry event (issue) via `ErrorLayer` + structured log
/// - `WARN`/`INFO` → breadcrumb via `BreadcrumbLayer` + structured log
/// - structured logs via `LogLayer` at `INFO` and above (`logs` feature)
/// - `DEBUG`/`TRACE` → ignored
///
/// The `fmt` layer (stdout/stderr) is desktop-only: on iOS/Android there is no
/// terminal, and writing to stdout/stderr may pollute the system log or be silently
/// dropped depending on the WebView configuration.
fn init_tracing() {
    use sentry::integrations::tracing::{BreadcrumbLayer, ErrorLayer, LogLayer, SpanLayer};
    use tracing::Level;
    use tracing_subscriber::filter::{LevelFilter, filter_fn};
    use tracing_subscriber::{Layer, layer::SubscriberExt, util::SubscriberInitExt};

    let registry = tracing_subscriber::registry()
        .with(SpanLayer::new().with_filter(LevelFilter::INFO))
        .with(BreadcrumbLayer::new().with_filter(filter_fn(|metadata| {
            matches!(*metadata.level(), Level::WARN | Level::INFO)
        })))
        .with(ErrorLayer::new().with_filter(LevelFilter::ERROR))
        .with(LogLayer::new().with_filter(LevelFilter::INFO));

    #[cfg(desktop)]
    let registry = registry.with(tracing_subscriber::fmt::layer());

    registry.init();
}

/// Initialize the Sentry client for native (Rust) crash reporting.
///
/// Returns `None` (no-op) when `SENTRY_DSN_TAURI` is empty/unset — this is the
/// dev/Dependabot path where no DSN is configured. The returned guard must be
/// held for the entire application lifetime; dropping it flushes pending
/// events and shuts down the transport background thread.
///
/// The `layer = "tauri"` scope tag distinguishes native events from WASM
/// events in the shared Sentry project (ADR-036).
///
/// `default_integrations` stays `true` (default) so the standard integrations
/// (backtrace, contexts, debug-images, panic, release-health) are registered.
/// The panic integration calls `client.flush(None)` synchronously inside the
/// panic hook — bounded by the OS TCP timeout rather than infinite. Accepting
/// this trade-off keeps the integration simple and is preferred over a custom
/// panic hook with manual integration registration (ADR-036 §6).
fn init_sentry() -> Option<sentry::ClientInitGuard> {
    let dsn: &str = env!("SENTRY_DSN_TAURI");
    if dsn.is_empty() {
        tracing::info!("[sentry] disabled (no SENTRY_DSN)");
        return None;
    }

    // Validate the DSN up-front: `ClientOptions::dsn` panics on an invalid
    // DSN string (sentry::init docs). Parse once to reject garbage here, then
    // pass the original string to the builder (which re-parses internally).
    if let Err(e) = dsn.parse::<sentry::types::Dsn>() {
        tracing::error!("[sentry] invalid DSN, disabling: {e}");
        return None;
    }

    let guard = sentry::init(
        sentry::ClientOptions::new()
            .dsn(dsn)
            .release(env!("SENTRY_RELEASE"))
            .environment(env!("SENTRY_ENVIRONMENT"))
            .send_default_pii(false)
            .traces_sample_rate(1.0)
            .in_app_include(["origa", "origa_ui", "origa_app"]),
    );

    sentry::configure_scope(|scope| {
        scope.set_tag("layer", "tauri");
    });

    tracing::info!(
        "[sentry] enabled (release={}, environment={})",
        env!("SENTRY_RELEASE"),
        env!("SENTRY_ENVIRONMENT")
    );

    Some(guard)
}

/// Initialize `rustls-platform-verifier` with the Android Application context.
///
/// On Android, reqwest (used by the Sentry transport) uses
/// `rustls-platform-verifier` for TLS certificate validation. The verifier
/// panics ("Expect rustls-platform-verifier to be initialized") unless
/// `init_with_env` has been called with a JNI `JNIEnv` and Application
/// context.
///
/// The JavaVM and Application context come from our own publication in
/// `android_context` (ADR-063) — `ndk_context::android_context()` is NOT
/// used here: since Tauri 2.11 (tao 0.35) nothing populates that global and
/// reading it aborts the process.
///
/// This must happen BEFORE `init_sentry()`, because the Sentry transport
/// creates a reqwest client that performs the first TLS handshake.
#[cfg(target_os = "android")]
fn init_platform_verifier_android() {
    use jni::JNIEnv;

    let Some(vm) = android_context::java_vm() else {
        tracing::error!("[rustls] no JavaVM published, skipping platform-verifier init");
        android_context::logcat_info("[rustls] init skipped: no JavaVM");
        return;
    };
    let Some(context) = android_context::app_context() else {
        tracing::error!("[rustls] no Application context published, skipping verifier init");
        android_context::logcat_info("[rustls] init skipped: no Application context");
        return;
    };

    // Attach the current thread to the JVM. The returned guard detaches
    // automatically when dropped; only the init call needs the env.
    let mut attached = match vm.attach_current_thread() {
        Ok(attached) => attached,
        Err(e) => {
            tracing::error!("[rustls] failed to attach thread to JVM: {e:?}");
            return;
        },
    };
    let env = &mut *attached;

    match rustls_platform_verifier::android::init_with_env(env, context) {
        Ok(()) => {
            // Both channels on purpose: tracing feeds Sentry in production
            // (ADR-036), logcat is the CI smoke-test marker (ADR-063).
            tracing::info!("[rustls] platform-verifier initialized for Android");
            android_context::logcat_info("[rustls] platform-verifier initialized for Android");
        },
        Err(e) => {
            tracing::error!("[rustls] platform-verifier init failed: {e:?}");
            android_context::logcat_info("[rustls] init failed");
        },
    }
}
