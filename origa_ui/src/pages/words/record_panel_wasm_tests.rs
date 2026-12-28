//! WASM render tests for the single record button of the audio tab
//! (uwuwu#3225).
//!
//! NOT TESTED HERE: the real native recognizer (the plugin is a
//! [`TauriMock`]), the real Whisper model (the microphone is stubbed before
//! any chunk reaches it), the Android system beep.

#![cfg(all(target_arch = "wasm32", test))]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::tick;
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::JsValue;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_test::*;

use crate::core::device_ai;
use crate::core::tauri_mock::{TauriMock, UserAgentOverride, all_available_caps, rejected_with};
use crate::i18n::use_i18n;
use crate::pages::words::audio_input_stage::AudioInputStage;
use crate::pages::words::record_session::RecordTiming;
use crate::test_support::{
    arm_task_panic_detector, assert_no_task_panic, create_wrapper, mount_with_i18n, wait_until,
};

wasm_bindgen_test_configure!(run_in_browser);

const ANDROID_UA: &str = "Mozilla/5.0 (Linux; Android 15; Pixel 6) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36";

/// Production timing is seconds; the tests run on milliseconds.
const FAST: RecordTiming = RecordTiming {
    start_timeout_ms: 100,
    retry_base_ms: 10,
};

// ═══════════════════════════════════════════════════════════════════════
// Scripted plugin
// ═══════════════════════════════════════════════════════════════════════

#[derive(Clone)]
enum Reply {
    Text(&'static str),
    Reject(&'static str, &'static str),
    /// Never settles until the test calls [`resolve_pending`].
    Pending,
}

thread_local! {
    static REPLIES: RefCell<VecDeque<Reply>> = const { RefCell::new(VecDeque::new()) };
    static PENDING: RefCell<Vec<js_sys::Function>> = const { RefCell::new(Vec::new()) };
    static LATE_STREAM_STOPS: Cell<u32> = const { Cell::new(0) };
    static DELIVERED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Recognizer calls the scripted plugin has seen.
    static CALLS: Cell<u32> = const { Cell::new(0) };
}

fn delivered() -> Vec<String> {
    DELIVERED.with(|slot| slot.borrow().clone())
}

fn script_plugin(replies: &[Reply]) -> TauriMock {
    REPLIES.with(|slot| *slot.borrow_mut() = replies.iter().cloned().collect());
    PENDING.with(|slot| slot.borrow_mut().clear());
    TauriMock::install(|command, _args| {
        if command
            .as_string()
            .unwrap_or_default()
            .ends_with("get_capabilities")
        {
            return all_available_caps();
        }
        if !command
            .as_string()
            .unwrap_or_default()
            .ends_with("get_capabilities")
        {
            CALLS.with(|count| count.set(count.get() + 1));
        }
        let reply = REPLIES
            .with(|slot| slot.borrow_mut().pop_front())
            .unwrap_or(Reply::Pending);
        match reply {
            Reply::Text(text) => {
                let result = js_sys::Object::new();
                js_sys::Reflect::set(
                    &result,
                    &JsValue::from_str("text"),
                    &JsValue::from_str(text),
                )
                .expect("set text");
                result.into()
            },
            Reply::Reject(code, message) => rejected_with(code, message),
            Reply::Pending => {
                let pending = js_sys::Promise::new(&mut |resolve, _reject| {
                    PENDING.with(|slot| slot.borrow_mut().push(resolve));
                });
                pending.into()
            },
        }
    })
}

/// Lets the hanging recognizer call of the session finish with `text`.
fn reset_calls() {
    CALLS.with(|count| count.set(0));
}

fn calls() -> u32 {
    CALLS.with(Cell::get)
}

fn resolve_pending(text: &str) {
    let resolve = PENDING
        .with(|slot| slot.borrow_mut().pop())
        .expect("a pending call");
    let result = js_sys::Object::new();
    js_sys::Reflect::set(
        &result,
        &JsValue::from_str("text"),
        &JsValue::from_str(text),
    )
    .expect("set text");
    resolve
        .call1(&JsValue::UNDEFINED, &result)
        .expect("resolve");
}

/// Pins the plugin platform (uwuwu#1098) and the shared device-ai state.
async fn plugin_platform(replies: &[Reply]) -> (TauriMock, UserAgentOverride) {
    let ua = UserAgentOverride::install(ANDROID_UA);
    let mock = script_plugin(replies);
    device_ai::reset_cached_capabilities();
    (mock, ua)
}

// ═══════════════════════════════════════════════════════════════════════
// Microphone stub (Whisper path)
// ═══════════════════════════════════════════════════════════════════════

enum Mic {
    Refused,
    /// Never grants until the test calls [`grant_mic_late`].
    Late,
    /// Grants a synthetic WebAudio stream: no microphone, no permission.
    Granted,
}

thread_local! {
    static MIC_RESOLVE: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
    static MIC_CLOSURE: RefCell<Option<Closure<dyn FnMut() -> JsValue>> > = const { RefCell::new(None) };
}

/// Replaces `navigator.mediaDevices.getUserMedia` for the rest of the test.
fn stub_microphone(mic: Mic) {
    let make = move || match mic {
        Mic::Refused => js_sys::Promise::reject(&js_sys::Error::new("NotAllowedError")).into(),
        Mic::Late => js_sys::Promise::new(&mut |resolve, _reject| {
            MIC_RESOLVE.with(|slot| *slot.borrow_mut() = Some(resolve));
        })
        .into(),
        Mic::Granted => granted_stream(),
    };
    let closure = Closure::wrap(Box::new(make) as Box<dyn FnMut() -> JsValue>);
    MIC_CLOSURE.with(|slot| *slot.borrow_mut() = Some(closure));
    let function = MIC_CLOSURE
        .with(|slot| slot.borrow().as_ref().expect("closure").as_ref().clone())
        .unchecked_into::<js_sys::Function>();
    let navigator = web_sys::window().expect("window").navigator();
    let devices = navigator.media_devices().expect("media devices");
    let original =
        js_sys::Reflect::get(&devices, &JsValue::from_str("getUserMedia")).expect("read original");
    // An own property shadows the prototype method.
    drop(original);
    js_sys::Reflect::set(&devices, &JsValue::from_str("getUserMedia"), &function)
        .expect("override getUserMedia");
}

/// A stream of a WebAudio destination node: the graph of the capture
/// accepts it like a microphone stream.
fn granted_stream() -> JsValue {
    let make = || -> Result<JsValue, JsValue> {
        let ctx = js_sys::Reflect::construct(
            &js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("AudioContext"))?
                .dyn_into::<js_sys::Function>()?,
            &js_sys::Array::new(),
        )?;
        let dest = js_sys::Reflect::get(&ctx, &JsValue::from_str("createMediaStreamDestination"))?
            .dyn_into::<js_sys::Function>()?
            .call0(&ctx)?;
        js_sys::Reflect::get(&dest, &JsValue::from_str("stream"))
    };
    js_sys::Promise::resolve(&make().expect("a WebAudio stream")).into()
}

/// Grants the late microphone request with a stream whose tracks count
/// their `stop()` calls.
fn grant_mic_late() {
    let resolve = MIC_RESOLVE
        .with(|slot| slot.borrow_mut().take())
        .expect("pending request");
    // A real prototype: `dyn_into::<MediaStreamTrack>` checks the brand.
    let ctor = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("MediaStreamTrack"))
        .expect("MediaStreamTrack constructor");
    let track_prototype = js_sys::Reflect::get(&ctor, &JsValue::from_str("prototype"))
        .expect("MediaStreamTrack.prototype");
    let track_prototype: js_sys::Object = track_prototype.unchecked_into();
    let track = js_sys::Object::create(&track_prototype);
    let on_stop =
        Closure::wrap(
            Box::new(|| LATE_STREAM_STOPS.with(|count| count.set(count.get() + 1)))
                as Box<dyn FnMut()>,
        );
    let stop = on_stop.as_ref().unchecked_ref::<js_sys::Function>().clone();
    on_stop.forget();
    js_sys::Reflect::set(&track, &JsValue::from_str("stop"), &stop).expect("set stop");
    let tracks = js_sys::Array::new();
    tracks.push(&track);
    let stream = js_sys::Object::new();
    let get_tracks =
        Closure::wrap(Box::new(move || tracks.clone()) as Box<dyn FnMut() -> js_sys::Array>);
    let get_tracks_fn = get_tracks
        .as_ref()
        .unchecked_ref::<js_sys::Function>()
        .clone();
    get_tracks.forget();
    js_sys::Reflect::set(
        &stream,
        &JsValue::from_str("getAudioTracks"),
        get_tracks_fn.as_ref(),
    )
    .expect("set getAudioTracks");
    resolve
        .call1(&JsValue::UNDEFINED, &stream)
        .expect("resolve mic");
}

// ═══════════════════════════════════════════════════════════════════════
// Stage
// ═══════════════════════════════════════════════════════════════════════

struct Stage {
    wrapper: web_sys::Element,
    strings: Strings,
}

/// User-visible strings of the mounted locale.
struct Strings {
    finishing: String,
    starting: String,
    unavailable: String,
    permission: String,
    recording_secs: String,
    start_failed: String,
    start_timeout: String,
    no_speech: String,
}

fn mount_stage(timing: RecordTiming) -> Stage {
    let wrapper = create_wrapper();
    DELIVERED.with(|slot| slot.borrow_mut().clear());
    let strings = Rc::new(RefCell::new(None));
    let strings_out = strings.clone();
    mount_with_i18n(&wrapper, move || {
        let i18n = use_i18n();
        let keys = i18n.get_keys();
        *strings_out.borrow_mut() = Some(Strings {
            finishing: keys.words().audio().record_finishing().inner().to_string(),
            starting: keys.words().audio().record_starting().inner().to_string(),
            recording_secs: keys.words().audio().recording_secs().inner().to_string(),
            unavailable: keys.words().audio().live_unavailable().inner().to_string(),
            permission: keys
                .words()
                .audio()
                .record_permission_required()
                .inner()
                .to_string(),
            start_failed: keys
                .words()
                .audio()
                .record_start_failed()
                .inner()
                .to_string(),
            start_timeout: keys
                .words()
                .audio()
                .record_start_timeout()
                .inner()
                .to_string(),
            no_speech: keys.words().audio().no_speech().inner().to_string(),
        });
        view! {
            <AudioInputStage
                is_open=Signal::derive(|| true)
                on_text_extracted=Callback::new(|text: String| {
                    DELIVERED.with(|slot| slot.borrow_mut().push(text))
                })
                on_error=Callback::new(|_: String| {})
                on_switch_to_text=Callback::new(|_: ()| {})
                record_timing=timing
            />
        }
        .into_any()
    });
    Stage {
        wrapper,
        strings: strings.borrow_mut().take().expect("strings captured"),
    }
}

impl Stage {
    fn find(&self, test_id: &str) -> Option<web_sys::HtmlElement> {
        self.wrapper
            .query_selector(&format!("[data-testid=\"{test_id}\"]"))
            .unwrap()
            .map(|node| node.unchecked_into())
    }

    fn click(&self, test_id: &str) {
        self.find(test_id)
            .unwrap_or_else(|| panic!("{test_id} must be on screen"))
            .dispatch_event(&leptos::ev::MouseEvent::new("click").unwrap())
            .unwrap();
    }

    fn alert_title(&self) -> Option<String> {
        self.wrapper
            .query_selector(".alert .alert-title")
            .unwrap()
            .map(|node| node.text_content().unwrap_or_default())
    }

    fn alert_message(&self) -> Option<String> {
        self.wrapper
            .query_selector(".alert .alert-message")
            .unwrap()
            .map(|node| node.text_content().unwrap_or_default())
    }

    fn text_content(&self) -> String {
        self.wrapper.text_content().unwrap_or_default()
    }

    async fn wait_until(&self, condition: impl Fn(&Stage) -> bool) {
        assert!(
            wait_until(|| condition(self), 200, 20,).await,
            "condition not met; stage text: {}",
            self.text_content()
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

/// The tab carries exactly one record button, with the shared test-id.
#[wasm_bindgen_test]
async fn audio_tab_renders_exactly_one_record_button() {
    let stage = mount_stage(FAST);
    tick().await;

    assert!(
        stage.find("words-record-btn").is_some(),
        "the audio tab must carry the record button"
    );
    assert_eq!(
        stage
            .wrapper
            .query_selector_all("[data-testid=\"words-record-btn\"]")
            .unwrap()
            .length(),
        1,
        "exactly one record button"
    );
    assert!(
        stage.find("words-long-record-start-btn").is_none(),
        "the old long-record button must be gone"
    );
}

/// A native session accumulates segments, and «Stop» hands the receiver
/// the full text once, after the hanging call settles.
#[wasm_bindgen_test]
async fn native_session_delivers_the_joined_text_once_after_stop() {
    // The log buffer is process-global: drain what earlier suites left.
    crate::core::log_capture::install();
    crate::core::log_capture::take_events();
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    let (_mock, _ua) = plugin_platform(&[
        Reply::Text("私は本を"),
        Reply::Text("読みます"),
        Reply::Pending,
    ])
    .await;
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    stage
        .wait_until(|s| s.text_content().contains("私は本を読みます"))
        .await;
    assert!(stage.find("words-record-stop-btn").is_some(), "stop button");

    stage.click("words-record-stop-btn");
    tick().await;
    assert!(
        stage.find("words-record-stop-btn").is_none(),
        "stop is gone"
    );
    assert!(
        stage.text_content().contains(&stage.strings.finishing),
        "the panel says it is finishing"
    );
    assert!(
        delivered().is_empty(),
        "nothing is delivered while the call hangs"
    );

    resolve_pending("。");
    stage.wait_until(|_| !delivered().is_empty()).await;
    {
        let delivered = delivered();
        assert_eq!(delivered.len(), 1, "the receiver is called once");
        assert_eq!(
            delivered[0], "私は本を読みます。",
            "segments join without spaces"
        );
    }
    assert!(stage.find("words-record-btn").is_some(), "back to idle");
    assert!(stage.alert_title().is_none(), "no warning");
    assert_no_task_panic("native session after stop");
}

/// Three recognizer refusals in a row end the session with a visible
/// reason instead of a dead button.
#[wasm_bindgen_test]
async fn three_native_failures_show_the_unavailable_warning() {
    // The log buffer is process-global: drain what earlier suites left.
    crate::core::log_capture::install();
    crate::core::log_capture::take_events();
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    let (_mock, _ua) = plugin_platform(&[
        Reply::Reject("SPEECH_RECOGNITION_FAILED", "engine broken"),
        Reply::Reject("SPEECH_RECOGNITION_FAILED", "engine broken"),
        Reply::Reject("SPEECH_RECOGNITION_FAILED", "engine broken"),
    ])
    .await;
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    stage
        .wait_until(|s| s.alert_title().as_deref() == Some(stage.strings.unavailable.as_str()))
        .await;
    assert!(
        stage
            .alert_message()
            .unwrap_or_default()
            .contains("engine broken"),
        "the platform reason is shown"
    );
    assert!(stage.find("words-record-btn").is_some(), "back to idle");
    assert!(delivered().is_empty());
    assert_no_task_panic("native failures");
}

/// A missing microphone permission asks for it at once, without the
/// retry loop that would report the recognizer as unavailable.
#[wasm_bindgen_test]
async fn native_permission_refusal_asks_for_the_permission() {
    // The log buffer is process-global: drain what earlier suites left.
    crate::core::log_capture::install();
    crate::core::log_capture::take_events();
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    let (_mock, _ua) =
        plugin_platform(&[Reply::Reject("PERMISSION_REQUIRED", "record audio")]).await;
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    stage
        .wait_until(|s| s.alert_title().as_deref() == Some(stage.strings.permission.as_str()))
        .await;
    assert!(stage.find("words-record-btn").is_some(), "back to idle");
    assert_no_task_panic("permission refusal");
}

/// Without a native recognizer the session records through Whisper; a
/// refused microphone is reported as text.
#[wasm_bindgen_test]
async fn whisper_start_refused_shows_the_start_failure() {
    // The log buffer is process-global: drain what earlier suites left.
    crate::core::log_capture::install();
    crate::core::log_capture::take_events();
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    device_ai::reset_cached_capabilities();
    stub_microphone(Mic::Refused);
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    stage
        .wait_until(|s| s.alert_title().as_deref() == Some(stage.strings.start_failed.as_str()))
        .await;
    assert!(
        stage
            .alert_message()
            .unwrap_or_default()
            .contains("NotAllowedError"),
        "the platform reason is shown"
    );
    assert!(stage.find("words-record-btn").is_some(), "back to idle");
    assert_no_task_panic("whisper refusal");
}

/// A microphone request that never answers ends with the timeout reason,
/// and the stream that arrives late is released.
#[wasm_bindgen_test]
async fn whisper_start_timeout_releases_the_late_stream() {
    // The log buffer is process-global: drain what earlier suites left.
    crate::core::log_capture::install();
    crate::core::log_capture::take_events();
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    device_ai::reset_cached_capabilities();
    LATE_STREAM_STOPS.with(|count| count.set(0));
    stub_microphone(Mic::Late);
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    stage
        .wait_until(|s| s.text_content().contains(&stage.strings.starting))
        .await;
    assert!(
        stage.text_content().contains(&stage.strings.starting)
            && !stage.text_content().contains(&stage.strings.finishing),
        "waiting for the start is not finishing"
    );
    stage
        .wait_until(|s| {
            s.alert_title().as_deref() == Some(stage.strings.start_failed.as_str())
                && s.alert_message().as_deref() == Some(stage.strings.start_timeout.as_str())
        })
        .await;
    assert!(stage.find("words-record-btn").is_some(), "back to idle");

    grant_mic_late();
    stage
        .wait_until(|_| LATE_STREAM_STOPS.with(std::cell::Cell::get) == 1)
        .await;
    assert!(
        stage.find("words-record-stop-btn").is_none(),
        "no capture starts late"
    );
    assert_no_task_panic("whisper timeout");
}

/// «Stop» on the Whisper path transcribes the chunks and returns the panel
/// to idle. The stop branch is chosen by the backend of the running
/// session: a Whisper session that stops like a native one waits forever
/// for a recognizer call that does not exist.
#[wasm_bindgen_test]
async fn whisper_session_stop_returns_the_panel_to_idle() {
    // The log buffer is process-global: drain what earlier suites left.
    crate::core::log_capture::install();
    crate::core::log_capture::take_events();
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    device_ai::reset_cached_capabilities();
    stub_microphone(Mic::Granted);
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    stage
        .wait_until(|s| s.find("words-record-stop-btn").is_some())
        .await;
    // A short capture holds less than one chunk: nothing reaches Whisper.
    gloo_timers::future::TimeoutFuture::new(300).await;
    stage.click("words-record-stop-btn");

    stage
        .wait_until(|s| {
            let finishing = s.strings.finishing.clone();
            s.find("words-record-btn").is_some() && !s.text_content().contains(&finishing)
        })
        .await;
    // Empty audio is reported as «no speech», through the Whisper branch.
    stage
        .wait_until(|s| s.alert_message().as_deref() == Some(s.strings.no_speech.as_str()))
        .await;
    assert_no_task_panic("whisper stop");
}

/// The timer runs on the native path too: the status line must not sit
/// at zero for the whole lesson.
#[wasm_bindgen_test]
async fn native_session_runs_the_timer() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    let (_mock, _ua) = plugin_platform(&[Reply::Pending]).await;
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    // Two ticks of the one-second timer.
    let two = stage.strings.recording_secs.replacen("{}", "2", 1);
    stage
        .wait_until(move |s| s.text_content().contains(&two))
        .await;
    assert!(
        stage.find("words-record-stop-btn").is_some(),
        "still recording"
    );
    assert_no_task_panic("native timer");
}

/// «Stop» pressed during the retry pause does not launch another
/// uninterruptible recognizer call.
#[wasm_bindgen_test]
async fn stop_during_the_retry_pause_launches_no_new_call() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    let (_mock, _ua) = plugin_platform(&[Reply::Reject("SPEECH_RECOGNITION_FAILED", "boom")]).await;
    reset_calls();
    let mut timing = FAST;
    timing.retry_base_ms = 400;
    let stage = mount_stage(timing);
    tick().await;

    stage.click("words-record-btn");
    // The first call refused; the session is in its retry pause.
    stage
        .wait_until(|s| s.find("words-record-stop-btn").is_some() && calls() == 1)
        .await;
    stage.click("words-record-stop-btn");
    gloo_timers::future::TimeoutFuture::new(1_000).await;

    assert_eq!(calls(), 1, "no second call after stop in the pause");
    assert!(stage.find("words-record-btn").is_some(), "back to idle");
    assert!(
        stage.alert_title().as_deref() != Some(stage.strings.unavailable.as_str()),
        "stop is not a failure"
    );
    assert_no_task_panic("stop in the retry pause");
}

/// The reason under the heading carries no plugin code.
#[wasm_bindgen_test]
async fn failure_reason_is_shown_without_the_code_prefix() {
    assert!(arm_task_panic_detector().await, "panic detector armed");
    let _serial = device_ai::test_serial_lock().lock().await;
    let (_mock, _ua) =
        plugin_platform(&[Reply::Reject("PERMISSION_REQUIRED", "record audio")]).await;
    let stage = mount_stage(FAST);
    tick().await;

    stage.click("words-record-btn");
    stage
        .wait_until(|s| s.alert_title().as_deref() == Some(stage.strings.permission.as_str()))
        .await;
    assert_eq!(
        stage.alert_message().as_deref(),
        Some("record audio"),
        "the code stays in the journal, not on the screen"
    );
    assert_no_task_panic("visible reason");
}
