//! Structural guard: Android package-visibility declaration for the
//! camera-capture intent (uwuwu#2486, defect layer C).
//!
//! Facts this gate pins (verified live on the Android 15 emulator,
//! task #2486 probes S0/S3): wry's file-chooser camera branch calls
//! `Intent(MediaStore.ACTION_IMAGE_CAPTURE).resolveActivity()` before
//! launching the camera. On Android 11+ package visibility makes that
//! resolve return null (logcat: AppsFilter BLOCKED the app → camera2)
//! unless the intent is declared in a `<queries>` block, and the
//! chooser silently falls back to the gallery picker — the exact
//! symptom the owner reported ("the button does nothing").
//!
//! The manifest lives in the generated `gen/android` tree by design;
//! a `tauri android init` regeneration drops this block. Without this
//! gate the breakage surfaces only as a dead camera button on a real
//! device — the wasm pins in `words_wasm_tests.rs` cover the DOM side
//! (label activation, accept token) but cannot see the manifest.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
const MANIFEST: &str = "gen/android/app/src/main/AndroidManifest.xml";

fn read_manifest() -> String {
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), MANIFEST);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path} must exist: {e}"))
}

/// The manifest with XML comments stripped: the block's own explanatory
/// comment names `ACTION_IMAGE_CAPTURE`, so a whole-file substring must
/// not be satisfiable by the comment alone — only a live declaration
/// counts (the `backup_rules_gate.rs` live-line pattern, XML edition).
fn manifest_without_comments() -> String {
    let manifest = read_manifest();
    let mut live = String::with_capacity(manifest.len());
    let mut rest = manifest.as_str();
    loop {
        match rest.find("<!--") {
            Some(start) => {
                live.push_str(&rest[..start]);
                rest = match rest[start + 4..].find("-->") {
                    Some(end) => &rest[start + 4 + end + 3..],
                    None => panic!("unterminated XML comment in {MANIFEST}"),
                };
            },
            None => {
                live.push_str(rest);
                break;
            },
        }
    }
    live
}

#[test]
fn manifest_declares_image_capture_queries_intent() {
    let live = manifest_without_comments();
    assert!(
        live.contains("<queries>"),
        "AndroidManifest.xml must declare a <queries> block for package \
         visibility (uwuwu#2486 layer C):\n{live}"
    );
    assert!(
        live.contains(r#"android:name="android.media.action.IMAGE_CAPTURE""#),
        "AndroidManifest.xml <queries> must declare the \
         android.media.action.IMAGE_CAPTURE intent, or wry's \
         resolveActivity returns null on Android 11+ and the camera \
         button silently falls back to the gallery picker \
         (uwuwu#2486):\n{live}"
    );
}

#[test]
fn image_capture_queries_intent_sits_inside_a_queries_block() {
    // A bare action string outside <queries> (e.g. moved into an
    // <activity> intent-filter) would satisfy the substring above while
    // resolveActivity still returns null — pin the containment too.
    let live = manifest_without_comments();
    let queries_open = live
        .find("<queries>")
        .expect("AndroidManifest.xml must contain a <queries> block");
    let queries_close = live
        .find("</queries>")
        .expect("AndroidManifest.xml <queries> block must be closed");
    let action_at = live
        .find(r#"android:name="android.media.action.IMAGE_CAPTURE""#)
        .expect("AndroidManifest.xml must declare the IMAGE_CAPTURE action");
    assert!(
        queries_open < action_at && action_at < queries_close,
        "the IMAGE_CAPTURE action must sit inside the <queries> block \
         (between <queries> at {queries_open} and </queries> at \
         {queries_close}), found at {action_at} (uwuwu#2486):\n{live}"
    );
}

#[test]
fn image_capture_action_sits_inside_an_intent_wrapper_in_queries() {
    // Test-review Low (uwuwu#2486 delta): a bare <action> directly under
    // <queries> without its <intent> wrapper satisfies both asserts
    // above while resolveActivity still returns null — the queries
    // schema is queries > intent > action, so pin the wrapper order
    // inside the extracted block, not just substring presence.
    let live = manifest_without_comments();
    let block = live
        .split("<queries>")
        .nth(1)
        .and_then(|rest| rest.split("</queries>").next())
        .unwrap_or_else(|| panic!("AndroidManifest.xml must contain a <queries> block:\n{live}"));
    let intent_open = block.find("<intent>").unwrap_or_else(|| {
        panic!("the <queries> block must wrap its action in <intent>:\n{block}")
    });
    let action_at = block
        .find(r#"android:name="android.media.action.IMAGE_CAPTURE""#)
        .unwrap_or_else(|| {
            panic!("the <queries> block must declare the IMAGE_CAPTURE action:\n{block}")
        });
    let intent_close = block
        .find("</intent>")
        .unwrap_or_else(|| panic!("the <intent> wrapper in <queries> must be closed:\n{block}"));
    assert!(
        intent_open < action_at && action_at < intent_close,
        "the IMAGE_CAPTURE action must sit inside an <intent> wrapper \
         within <queries> (intent at {intent_open}, action at \
         {action_at}, /intent at {intent_close}) (uwuwu#2486):\n{block}"
    );
}
