//! CI selftest marker bridge (task 20261104060604, GH #854).
//!
//! The WASM selftest deep-link handler reports its feature-probe outcome
//! through this command, and the native side writes it to logcat under the
//! app's own `I/origa` tag — the stable, grep-able channel the Android
//! smoke script asserts on (the ADR-063 marker precedent; tracing has no
//! logcat backend in this app, and WebView console output lands under the
//! foreign `Tauri/Console` tag). A broken bridge means the smoke job fails
//! on the missing marker, which is the end-to-end coverage this one-line
//! transit needs.
//!
//! Probe ride-along (the input side of this bridge): the smoke script fires
//! `origa://selftest-ocr` and the frontend listener picks it off the plugin
//! channel `deep-link://new-url`. That channel's wire contract belongs to
//! tauri-plugin-deep-link — the payload is a JSON string array, the URL is
//! `payload[0]` — and is pinned by the wasm contract test in
//! `origa_ui/src/core/tauri.rs` (bug #408 shipped as `event.url` readers
//! that never matched, silently killing the warm deep-link paths on
//! Android).
//!
//! Registered unconditionally like `request_app_review`; non-Android builds
//! just log (the command never receives probes there — the selftest
//! listener mounts on Android only).

/// Carries a selftest marker to the app's logcat marker channel.
#[tauri::command]
pub(crate) fn selftest_marker(message: String) {
    #[cfg(target_os = "android")]
    crate::android_context::logcat_info(&message);
    #[cfg(not(target_os = "android"))]
    tracing::info!("{message}");
}

/// Live JNI-resolve probe (uwuwu#2461): proves the two reflective JNI
/// contracts of #1903 still resolve on a real device — `SecureAuthKv`
/// (context publication, app classloader, 3-arg `Class.forName`, static
/// `get` on a missing key) and `ShareBuffer` (same resolve + `takePending`).
/// The frontend emits the returned payload verbatim as the
/// `[selftest] jni …` marker; a dead resolve surfaces as the `Err` arm
/// instead of the silent degrade the product paths intentionally keep.
///
/// Ok payload grammar (pinned by the host test below):
/// `SecureAuthKv=ok ShareBuffer=ok` (a pending share was drained) or
/// `SecureAuthKv=ok ShareBuffer=empty` (buffer empty — resolve+call
/// reached the Kotlin side). Err payload: `<Class>: <error>`.
#[tauri::command]
pub(crate) fn jni_selftest_probe() -> Result<String, String> {
    #[cfg(target_os = "android")]
    {
        use crate::auth_store::AuthKvStore;

        // Missing key: Kotlin returns null before touching the Keystore
        // key (SecureAuthKv.kt `get`) — no key material is created, the
        // only side effect is the `mkdirs` any `get` performs.
        let secure = crate::secure_kv_android::AndroidSecureKv
            .get("__selftest_missing_key__")
            .map(|_| ())
            .map_err(|e| format!("SecureAuthKv: {e}"));
        // Consumes a pending share if one exists — smoke-only trigger
        // (fresh install, buffer empty), same accepted risk class as the
        // OCR probe link.
        let share = crate::share_intake::take_android_pending_result()
            .map(|pending| pending.is_some())
            .map_err(|e| format!("ShareBuffer: {e}"));
        jni_payload(secure, share)
    }
    #[cfg(not(target_os = "android"))]
    {
        Err("jni probe is android-only".to_string())
    }
}

/// Payload grammar of [`jni_selftest_probe`], split out so the host tests
/// pin the exact wire strings the smoke script greps for. `share` Ok
/// carries whether a pending share was present (`ok`) or the buffer was
/// empty (`empty`).
#[cfg(any(target_os = "android", test))]
fn jni_payload(secure: Result<(), String>, share: Result<bool, String>) -> Result<String, String> {
    secure?;
    let share_status = if share? { "ok" } else { "empty" };
    Ok(format!("SecureAuthKv=ok ShareBuffer={share_status}"))
}

#[cfg(test)]
mod tests {
    use super::jni_payload;

    /// Structural contract (the include_str! guard pattern of
    /// tests/build_config.rs): the Android arm must write to logcat — the
    /// only channel the CI smoke job observes (ADR-063) — and the fallback
    /// arm must log somewhere on the remaining platforms. Compiling both
    /// arms per-target is enforced by the cfg attributes themselves (each
    /// platform build compiles exactly one).
    #[test]
    fn bridge_targets_the_ci_observable_channel() {
        let src = include_str!("selftest_marker.rs");
        assert!(
            src.contains("android_context::logcat_info"),
            "the Android arm must write logcat (ADR-063) — found no logcat call"
        );
        assert!(
            src.contains("tracing::info!"),
            "the non-Android arm must log through tracing — found no tracing call"
        );
    }

    /// Ok-payload grammar (uwuwu#2461): the smoke script greps the marker
    /// the frontend builds from this payload, so both statuses and both
    /// Err prefixes are pinned verbatim here.
    #[test]
    fn jni_probe_payload_grammar() {
        assert_eq!(
            jni_payload(Ok(()), Ok(true)).expect("drained pending"),
            "SecureAuthKv=ok ShareBuffer=ok"
        );
        assert_eq!(
            jni_payload(Ok(()), Ok(false)).expect("empty buffer"),
            "SecureAuthKv=ok ShareBuffer=empty"
        );
        assert_eq!(
            jni_payload(Err("SecureAuthKv: boom".to_string()), Ok(false)),
            Err("SecureAuthKv: boom".to_string())
        );
        assert_eq!(
            jni_payload(Ok(()), Err("ShareBuffer: boom".to_string())),
            Err("ShareBuffer: boom".to_string())
        );
    }
}
