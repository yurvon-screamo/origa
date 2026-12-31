//! Integration tests for the Android smoke script's device boundary (#1486).
//!
//! The freezer knob is applied through `adb shell device_config` before the
//! APK is reinstalled, and the script must fail closed when the device does
//! not accept it. A scripted `adb` stands in for the emulator: the script is
//! executed as a black box and only its observable behaviour (exit status,
//! diagnostics, whether `install -r` was reached) is asserted. No device or
//! network is needed, so these tests run in the normal host test contour.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_RIG: AtomicUsize = AtomicUsize::new(0);

const ADB_STUB: &str = r#"#!/usr/bin/env bash
set -u
STATE="${STUB_STATE_DIR:?}"
case "$*" in
    devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
    "shell getprop sys.boot_completed") printf '1\n' ;;
    "shell device_config put activity_manager max_cached_processes 0")
        printf '%s' "${STUB_FREEZER_VALUE:-0}" > "$STATE/freezer" ;;
    "shell device_config get activity_manager max_cached_processes")
        cat "$STATE/freezer" 2>/dev/null || printf 'null\n' ;;
    "install -r "*)
        printf 'ok' > "$STATE/installed" ;;
    "logcat -c")
        printf 'I origa : [android-context] published\nI origa : [rustls] platform-verifier initialized for Android\n' > "$STATE/log" ;;
    "shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER net.uwuwu.origa")
        printf 'net.uwuwu.origa/.MainActivity\n' ;;
    "shell am start -n net.uwuwu.origa/.MainActivity") : ;;
    "shell pidof net.uwuwu.origa") printf '1234\n' ;;
    "shell am start -a android.intent.action.VIEW -d origa://selftest-ocr")
        if [ "${STUB_ECHO_ONLY:-0}" = "1" ]; then
            printf 'I Tauri/Console : [selftest-diag] reporting marker: [selftest] ocr ok: x\n' >> "$STATE/log"
            printf 'I Tauri/Console : [selftest-diag] reporting marker: [selftest] jni ok: x\n' >> "$STATE/log"
        else
            printf 'I Tauri/Console : [selftest-diag] pull matched tick=1 class=matched\n' >> "$STATE/log"
            printf 'I origa : [deep-link] get_current pull: origa://selftest-ocr\n' >> "$STATE/log"
            printf 'I origa : [selftest] ocr ok: 日本語\n' >> "$STATE/log"
            printf '%s' "${STUB_JNI_LINE:-}" >> "$STATE/log"
        fi ;;
    "logcat -d") cat "$STATE/log" 2>/dev/null || true ;;
    *) : ;;
esac
"#;

/// The jni marker line the stub emits on the selftest deep link: the
/// green-path ok line (uwuwu#2461 probe queue: OCR, then JNI).
const JNI_OK_LINE: &str = "I origa : [selftest] jni ok: SecureAuthKv=ok ShareBuffer=empty\n";

struct SmokeRig {
    dir: PathBuf,
    freezer_value: String,
    jni_line: String,
    selftest_timeout_s: u64,
    echo_only: bool,
}

impl SmokeRig {
    /// `freezer_value` models what `device_config get` reports after the
    /// script's `put`: "0" on an emulator that accepts the knob, anything
    /// else on a device where it is unavailable or ignored.
    fn new(freezer_value: &str) -> Self {
        Self::with_jni_line(freezer_value, JNI_OK_LINE)
    }

    /// `jni_line` is the logcat line the stub appends when the selftest
    /// deep link fires — an ok line, a `failed:` line, or empty (the probe
    /// never reports: silence must fail the script, uwuwu#2461).
    fn with_jni_line(freezer_value: &str, jni_line: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "origa-smoke-gate-{}-{}",
            std::process::id(),
            NEXT_RIG.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).expect("create smoke rig dir");
        fs::write(dir.join("adb-stub"), ADB_STUB).expect("write adb stub");
        fs::set_permissions(dir.join("adb-stub"), fs::Permissions::from_mode(0o755))
            .expect("make adb stub executable");
        fs::write(dir.join("test.apk"), b"fake apk").expect("write fake apk");

        Self {
            dir,
            freezer_value: freezer_value.to_string(),
            jni_line: jni_line.to_string(),
            selftest_timeout_s: 10,
            echo_only: false,
        }
    }

    /// Echo-only rig (code-review High, uwuwu#2869 round 2): the logcat
    /// carries only console echo lines with the marker literal and no
    /// native `I origa` marker — the dead-bridge shape. The script must
    /// not accept the echo as a marker.
    fn with_echo_only(mut self) -> Self {
        self.echo_only = true;
        self
    }

    /// Shorten the selftest wait for the silence scenario (the rig must
    /// not burn the full budget in a host test).
    fn with_selftest_timeout(mut self, seconds: u64) -> Self {
        self.selftest_timeout_s = seconds;
        self
    }

    fn run(&self) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/android_smoke.sh");
        Command::new("bash")
            .arg(script)
            .arg(self.dir.join("test.apk"))
            .env("ADB", self.dir.join("adb-stub"))
            .env("STUB_STATE_DIR", &self.dir)
            .env("STUB_FREEZER_VALUE", &self.freezer_value)
            .env("STUB_JNI_LINE", &self.jni_line)
            .env("STUB_ECHO_ONLY", if self.echo_only { "1" } else { "0" })
            .env("EMU_LOG", self.dir.join("emulator.log"))
            .env("BOOT_TIMEOUT_S", "5")
            .env("SETTLE_S", "0")
            .env("SELFTEST_TIMEOUT_S", self.selftest_timeout_s.to_string())
            .output()
            .expect("run android_smoke.sh")
    }

    fn reached_install(&self) -> bool {
        self.dir.join("installed").exists()
    }
}

impl Drop for SmokeRig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn smoke_script_runs_the_warm_path_when_the_freezer_knob_applies() {
    // Arrange
    let rig = SmokeRig::new("0");

    // Act
    let output = rig.run();

    // Assert
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "smoke script must pass with the freezer knob applied; stdout={stdout}, stderr={stderr}"
    );
    assert!(
        stdout.contains("[selftest] ocr ok"),
        "the warm selftest marker must be accepted; stdout={stdout}"
    );
    assert!(
        stdout.contains("[selftest] jni ok"),
        "the JNI resolve marker must be accepted on the same selftest link (uwuwu#2461); stdout={stdout}"
    );
    assert!(
        rig.reached_install(),
        "the script must reach `install -r` after the knob is verified"
    );
}

/// The success path prints the filtered diagnostics too (uwuwu#2869): the
/// PR live gate proves the stage diagnostics are alive from the green
/// job log, which archives no logcat artifact. Without the success-path
/// dump this test is red — the script prints only the two markers and OK.
#[test]
fn smoke_script_prints_selftest_diagnostics_on_the_success_path() {
    // Arrange
    let rig = SmokeRig::new("0");

    // Act
    let output = rig.run();

    // Assert
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");
    assert!(
        output.status.success(),
        "smoke script must pass on the warm path; stdout={stdout}, stderr={stderr}"
    );
    assert!(
        combined.contains("[selftest-diag] pull matched"),
        "the JS stage diagnostics must reach the job log on success; combined={combined}"
    );
    assert!(
        combined.contains("[deep-link] get_current pull"),
        "the host pull log must reach the job log on success; combined={combined}"
    );
}

/// Dead-bridge shape (code-review High, uwuwu#2869 round 2): console
/// echo lines carrying the marker literal must never satisfy the marker
/// grep — only native `I origa` lines count, so a dead `selftest_marker`
/// bridge stays red instead of false-green.
#[test]
fn smoke_script_rejects_console_echo_when_the_native_bridge_is_dead() {
    // Arrange — echo only, no native marker lines at all.
    let rig = SmokeRig::new("0").with_echo_only().with_selftest_timeout(3);

    // Act
    let output = rig.run();

    // Assert
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !output.status.success(),
        "console echo must not satisfy the marker grep; stdout={stdout}, stderr={stderr}"
    );
    assert!(
        stderr.contains("marker never appeared"),
        "the failure must name the missing native marker; stderr={stderr}"
    );
}

#[test]
fn smoke_script_fails_when_the_jni_probe_reports_failed() {
    // Arrange — the dead-resolve shape of #1903: the probe reports the
    // failing class instead of going silent.
    let rig = SmokeRig::with_jni_line(
        "0",
        "I origa : [selftest] jni failed: SecureAuthKv: Class.forName failed: NoSuchMethodError\n",
    );

    // Act
    let output = rig.run();

    // Assert
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "a `jni failed` marker must fail the smoke run; stderr={stderr}"
    );
    assert!(
        stderr.contains("JNI selftest failed") && stderr.contains("SecureAuthKv"),
        "the failure must name the JNI probe and the failing class; stderr={stderr}"
    );
}

#[test]
fn smoke_script_fails_when_the_jni_probe_stays_silent() {
    // Arrange — the probe never reports (listener not mounted / bridge
    // broken): silence is a failure, never a pass.
    let rig = SmokeRig::with_jni_line("0", "").with_selftest_timeout(3);

    // Act
    let output = rig.run();

    // Assert
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "a missing jni marker at the deadline must fail the smoke run; stderr={stderr}"
    );
    assert!(
        stderr.contains("JNI selftest marker never appeared"),
        "the failure must name the missing JNI marker; stderr={stderr}"
    );
}

#[test]
fn smoke_script_refuses_to_install_when_the_freezer_knob_is_not_applied() {
    // Arrange — the device ignores `device_config put` and still reports a
    // non-zero value (the user-build/physical-device case from the review).
    let rig = SmokeRig::new("null");

    // Act
    let output = rig.run();

    // Assert
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "an unverified freezer knob must fail the smoke run"
    );
    assert!(
        stderr.contains("max_cached_processes knob did not apply"),
        "the failure must name the knob, not hide behind a later timeout; stderr={stderr}"
    );
    assert!(
        !rig.reached_install(),
        "install must not start until the knob is verified"
    );
}
