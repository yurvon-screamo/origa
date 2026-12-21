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
        .split_once("#[cfg(test)]")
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
    // No diag line may pass the raw marker text or the raw URL to the
    // format machinery (code-review High/Low, uwuwu#2869 rounds 2-3):
    // the marker carries the grep-able `[selftest] ocr ok` literal the
    // smoke script accepts, so echoing it into the console channel
    // would satisfy the marker grep with the bridge dead; the URL
    // carries oauth secrets in the query. Classification
    // (pull_class / kind+outcome) only. Mechanically, on every
    // `info!(` statement: (a) no named/debug substitution of either
    // value inside the format literal (`{marker`, `{url` prefixes);
    // (b) with string literals stripped, no code token is exactly
    // `marker` or `url` — positional passes (`info!("… {:?}", url)`)
    // included.
    let mut statements = 0;
    let mut rest = production;
    while let Some((_, tail)) = rest.split_once("info!(") {
        let end = tail.find(");").expect("info! statement must be terminated");
        let statement = &tail[..end];
        statements += 1;
        for forbidden in ["{marker", "{url"] {
            assert!(
                !statement.contains(forbidden),
                "diag line interpolates `{forbidden}…` — marker literals and raw \
                 URLs must never reach the console channel; statement: {statement}"
            );
        }
        let code_only: String = statement
            .split('"')
            .enumerate()
            .filter(|(index, _)| index % 2 == 0)
            .map(|(_, part)| part)
            .collect::<Vec<_>>()
            .join(" ");
        for token in code_only.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            assert!(
                token != "url" && token != "marker",
                "diag line passes `{token}` positionally — marker literals and raw \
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
        .split_once("#[cfg(test)]")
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
        let crc_stored = u32::from_be_bytes(raw[pos + 8 + len..pos + 12 + len].try_into().unwrap());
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
