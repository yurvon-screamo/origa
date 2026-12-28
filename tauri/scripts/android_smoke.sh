#!/usr/bin/env bash
# Android smoke test: install a debug APK on a booted emulator, launch the
# app, and assert that the process stays alive AND that the startup
# invariants observable via logcat hold:
#   1. the JavaVM/Application publication into ndk-context succeeded
#      (marker: "[android-context] published");
#   2. rustls-platform-verifier initialized (marker: "[rustls]
#      platform-verifier initialized for Android");
#   3. the ndk-context panic text is absent;
#   4. the JNI selftest probe resolved SecureAuthKv and ShareBuffer over
#      JNI on-device (marker: "[selftest] jni ok: SecureAuthKv=ok
#      ShareBuffer=…") — the #1903 reflective-resolve contract, proven
#      live instead of by a tester canary (uwuwu#2461).
# All markers are emitted through android.util.Log (JNI) — the app's only
# reliable logcat channel: tracing has no logcat backend and native
# stdout/stderr go to /dev/null regardless of debuggability (ADR-063).
#
# Usage: android_smoke.sh <apk-path> [package-id]
# Env: ADB (default "adb"), BOOT_TIMEOUT_S, LAUNCH_TIMEOUT_S, SETTLE_S,
#      SELFTEST_TIMEOUT_S (selftest markers wait budget, default 120).
# Requires: adb in PATH; an emulator/device already attached (boot is
# awaited here).
set -euo pipefail

ADB="${ADB:-adb}"
APK="${1:?usage: android_smoke.sh <apk-path> [package-id]}"
PACKAGE="${2:-net.uwuwu.origa}"
BOOT_TIMEOUT_S="${BOOT_TIMEOUT_S:-300}"
LAUNCH_TIMEOUT_S="${LAUNCH_TIMEOUT_S:-15}"
SETTLE_S="${SETTLE_S:-5}"

MARKER_CONTEXT='[android-context] published'
MARKER_RUSTLS='[rustls] platform-verifier initialized for Android'
PANIC_TEXT='android context was not initialized'

fail() {
	echo "::error::android-smoke: $1" >&2
	echo "--- emulator.log tail ---" >&2
	tail -n 40 "${EMU_LOG:-/tmp/emulator.log}" >&2 2>/dev/null || true
	# Filtered dump first (task #3262): the raw tail is flooded by system
	# process spam at the moment of death, so the app's own crash lines
	# scroll out of the last 200 before anyone reads them. The crash
	# buffer holds the FATAL/tombstone record separately.
	echo "--- logcat crash buffer ---" >&2
	$ADB logcat -d -b crash 2>/dev/null | tail -n 100 >&2 || true
	echo "--- logcat filtered (package/runtime) ---" >&2
	$ADB logcat -d 2>/dev/null |
		grep -E 'net\.uwuwu\.origa|AndroidRuntime|FATAL EXCEPTION|origa *:|[Ww]ry|WebView|tauri' |
		tail -n 200 >&2 || true
	echo "--- logcat tail ---" >&2
	$ADB logcat -d 2>/dev/null | tail -n 200 >&2 || true
	exit 1
}

# adb pidof exits non-zero when the process is absent; strip whitespace from
# the (possibly CRLF-terminated) shell output.
pid_of() {
	# Keep inner whitespace (multiple pids must stay "123 456", not "123456").
	$ADB shell pidof "$PACKAGE" 2>/dev/null | tr -d '\r' || true
}

[ -f "$APK" ] || fail "APK not found: $APK"

echo "android-smoke: waiting for device attachment + boot completion"
# Bounded replacement for `adb wait-for-device` (which hangs forever when
# the emulator process died before registering a transport).
deadline=$(($(date +%s) + BOOT_TIMEOUT_S))
until $ADB devices | awk 'NR>1 && $2=="device"' | grep -q .; do
	[ "$(date +%s)" -lt "$deadline" ] || fail "no device attached within ${BOOT_TIMEOUT_S}s (emulator may have crashed - see emulator.log above)"
	sleep 2
done
deadline=$(($(date +%s) + BOOT_TIMEOUT_S))
until [ "$($ADB shell getprop sys.boot_completed 2>/dev/null | tr -d '[:space:]\r')" = "1" ]; do
	[ "$(date +%s)" -lt "$deadline" ] || fail "emulator did not finish booting in ${BOOT_TIMEOUT_S}s"
	sleep 2
done

# Android 12+ freezes idle processes, including the WebView renderer
# (com.google.android.webview:sandboxed_process0), after ~1 min without JS
# work — even while the app's activity is on top. A deep link fired during
# the frozen window is delivered by the OS onNewIntent path (the app
# process is alive) but its emit into the page queues in the binder and
# reaches JS only when something unfreezes the renderer — minutes later,
# past the selftest budget (task #1486: live repro, 180s+ silence on AVD
# origa_api35; the red run's event actually arrived ~3 min late). Fresh
# installs stay green only because the fire lands inside the renderer's
# busy init window. Disabling process caching for this emulator session
# keeps the renderer unfrozen; warm deep links then arrive in seconds
# (verified live: 100s idle -> delivery ~5s). The knob is idempotent and
# persists until the emulator reboots; CI re-applies it every run.
$ADB shell device_config put activity_manager max_cached_processes 0 >/dev/null 2>&1 || true
[ "$($ADB shell device_config get activity_manager max_cached_processes 2>/dev/null | tr -d '[:space:]\r')" = "0" ] ||
	fail "max_cached_processes knob did not apply - the cached-apps freezer will re-introduce warm deep-link stalls"

echo "android-smoke: installing $APK"
$ADB install -r "$APK" >/dev/null 2>&1 || fail "adb install failed for $APK"
$ADB logcat -c

activity="$($ADB shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$PACKAGE" 2>/dev/null | tail -n 1 | tr -d '[:space:]\r' || true)"
[ -n "$activity" ] || fail "could not resolve launcher activity for $PACKAGE"
echo "android-smoke: launching $activity"
$ADB shell am start -n "$activity" >/dev/null || fail "am start failed for $activity"

deadline=$(($(date +%s) + LAUNCH_TIMEOUT_S))
until [ -n "$(pid_of)" ]; do
	[ "$(date +%s)" -lt "$deadline" ] || fail "process $PACKAGE did not start within ${LAUNCH_TIMEOUT_S}s"
	sleep 1
done

sleep "$SETTLE_S"
pid="$(pid_of)"
[ -n "$pid" ] || fail "process $PACKAGE died within ${SETTLE_S}s of launch"

logcat="$($ADB logcat -d 2>/dev/null || true)"

case "$logcat" in
*"$PANIC_TEXT"*) fail "ndk-context panic text found in logcat" ;;
esac
case "$logcat" in
*"$MARKER_CONTEXT"*) : ;;
*) fail "context publication marker missing in logcat (app alive but startup invariant violated)" ;;
esac
case "$logcat" in
*"$MARKER_RUSTLS"*) : ;;
*) fail "rustls platform-verifier init marker missing in logcat (app alive but verifier not initialized)" ;;
esac

# Feature selftest (task 20261104060604, GH #854): the liveness markers
# above say nothing about whether a feature actually works on this
# platform — #701 shipped a dead Android OCR behind a green CI. Fire the
# selftest deep link and wait for BOTH outcome markers the frontend
# reports through the native logcat bridge (`selftest_marker` command):
# "[selftest] ocr ok: …" (OCR probe) and "[selftest] jni ok: …" (JNI
# resolve probe, uwuwu#2461 — same link, the probe queue runs OCR then
# JNI). A `failed:` marker on either, or silence to the deadline, fails
# the job — fail-fast on the first failure line seen.
echo "android-smoke: firing OCR + JNI feature selftest deep link"
$ADB shell am start -a android.intent.action.VIEW -d "origa://selftest-ocr" >/dev/null 2>&1 ||
	fail "selftest deep link failed to fire (activity resolve error)"
SELFTEST_TIMEOUT_S="${SELFTEST_TIMEOUT_S:-120}"
deadline=$(($(date +%s) + SELFTEST_TIMEOUT_S))
marker=""
jni_marker=""
while [ "$(date +%s)" -lt "$deadline" ]; do
	# Grep bound to the native `origa` tag — the default `adb logcat -d`
	# format separates level and tag with a space on API 34 (`I origa   :`),
	# so `origa *:` covers it and the older `I/origa:` form. A bare
	# message substring is NOT enough (uwuwu#2869 review round 2): the
	# JS console channel (`Tauri/Console`) carries `[selftest-diag]`
	# lines, and any echo of the marker literal there would satisfy the
	# grep with the `selftest_marker` bridge dead — a false green. Only
	# native-tag lines prove the bridge delivered.
	marker="$($ADB logcat -d 2>/dev/null | grep -E 'origa *: \[selftest\] ocr' | tail -n 1 | tr -d '\r' || true)"
	jni_marker="$($ADB logcat -d 2>/dev/null | grep -E 'origa *: \[selftest\] jni' | tail -n 1 | tr -d '\r' || true)"
	case "$jni_marker" in
	*"[selftest] jni failed"*) fail "JNI selftest failed: $jni_marker" ;;
	esac
	case "$marker" in
	*"[selftest] ocr failed"*) fail "OCR selftest failed: $marker" ;;
	esac
	# Both markers collected — the JNI probe rides the same link right
	# after OCR (millisecond native calls), so one shared deadline over
	# SELFTEST_TIMEOUT_S is the whole budget; no second wait is spawned.
	[ -n "$marker" ] && [ -n "$jni_marker" ] && break
	sleep 2
done

dump_selftest_diagnostics() {
	echo "--- selftest diagnostics (filtered logcat) ---"
	$ADB logcat -d 2>/dev/null |
		grep -iE 'selftest|jni|deep-link|Tauri/Console|AndroidRuntime|FATAL EXCEPTION' |
		tail -n 50 >&2 || true
}

case "$marker" in
*"[selftest] ocr ok"*) echo "android-smoke: OCR selftest passed ($marker)" ;;
"")
	dump_selftest_diagnostics
	fail "OCR selftest marker never appeared within ${SELFTEST_TIMEOUT_S}s (probe hung, listener not mounted, or the logcat bridge is broken)"
	;;
*) fail "OCR selftest failed: $marker" ;;
esac
case "$jni_marker" in
*"[selftest] jni ok"*) echo "android-smoke: JNI selftest passed ($jni_marker)" ;;
"")
	dump_selftest_diagnostics
	fail "JNI selftest marker never appeared within ${SELFTEST_TIMEOUT_S}s (JNI resolve probe hung, listener not mounted, or the logcat bridge is broken)"
	;;
*) fail "JNI selftest failed: $jni_marker" ;;
esac

# Success path also dumps the stage diagnostics (uwuwu#2869): the job log
# is the only artifact a green run keeps, and the PR live gate proves the
# diagnostics alive from it — a dump printed only on failure would leave
# the green path's diagnostics unproven until the next red run.
dump_selftest_diagnostics

echo "android-smoke: OK (pid=$pid, publication + verifier markers present, no panic, OCR + JNI selftests passed)"
