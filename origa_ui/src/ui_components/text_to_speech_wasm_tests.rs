//! WASM pins for the `plugin:tts|get_voices` contract in
//! [`super::text_to_speech`](#2998): the invoke args must carry a `payload`
//! key (its absence is rejected by IPC before the command runs), and the
//! response must be unwrapped from both the `{voices: [...]}` object the
//! plugin returns and a bare array.

#![cfg(all(target_arch = "wasm32", test))]

use leptos::wasm_bindgen::JsValue;
use wasm_bindgen_test::*;

use super::text_to_speech::{build_get_voices_args, voices_array_from_response};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn get_voices_args_contains_payload_key() {
    let args = build_get_voices_args();

    assert!(
        js_sys::Reflect::has(&args, &JsValue::from_str("payload"))
            .expect("payload lookup must not throw"),
        "get_voices args must contain the payload key the IPC layer requires"
    );

    let payload = js_sys::Reflect::get(&args, &JsValue::from_str("payload"))
        .expect("payload read must not throw");
    assert!(
        payload.is_object(),
        "get_voices payload must be an object (empty is valid: language defaults server-side)"
    );
}

fn voice_object(id: &str) -> JsValue {
    let voice = js_sys::Object::new();
    js_sys::Reflect::set(&voice, &JsValue::from_str("id"), &JsValue::from_str(id))
        .expect("id set must not throw");
    voice.into()
}

#[wasm_bindgen_test]
fn voices_response_object_with_voices_key_is_unwrapped() {
    let voices = js_sys::Array::new();
    voices.push(&voice_object("v1"));

    let response = js_sys::Object::new();
    js_sys::Reflect::set(&response, &JsValue::from_str("voices"), &voices)
        .expect("voices set must not throw");

    let unwrapped = voices_array_from_response(&response.into());
    assert_eq!(
        unwrapped.length(),
        1,
        "the {{voices: [...]}} response form must yield its inner array, not an empty list"
    );
}

#[wasm_bindgen_test]
fn voices_response_bare_array_is_unwrapped() {
    let voices = js_sys::Array::new();
    voices.push(&voice_object("v1"));
    voices.push(&voice_object("v2"));

    let unwrapped = voices_array_from_response(&voices.into());
    assert_eq!(
        unwrapped.length(),
        2,
        "a bare array response must pass through unchanged"
    );
}
