// Record panel of the audio tab (uwuwu#3225): one button, one session.
//
// The backend is chosen at the press. With a native recognizer the session
// is a loop of one-shot `speech_recognize` calls (the plugin has no stop
// command, see `record_session.rs`). Without one the session is the
// long-form microphone capture (AU-3): WebAudio records mono PCM at a
// 16 kHz AudioContext (the browser resamples the mic input), 30-second
// chunks are encoded to WAV while recording, so memory grows ~1 MB per
// chunk, and Whisper transcribes them. MediaRecorder is deliberately not
// used — its webm/opus output has no decoder in the stack. Browser-only
// module (mic capture through the WebAudio graph).
//
// Capture state lives in thread_locals (the pattern of the cached Whisper
// model): the UI callbacks are Send-gated, and Rc handles are not.
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::cell::RefCell;
use tracing::info;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use super::asr_provider::{self, LiveOutcome};
use super::audio_chunks::{WavChunk, encode_wav_s16_mono};
use super::audio_transcribe::{
    AudioState, TranscribeContext, run_chunk_loop, transcribe_wav_bytes,
};
use super::record_session::{Backend, RecordTiming, Segment, SessionState, StartError, Step};
use crate::i18n::{t, use_i18n};
use crate::ui_components::{Button, ButtonVariant, Text, TextSize, TypographyVariant};

const CHUNK_SECONDS: f64 = 30.0;
const TARGET_RATE: u32 = 16_000;

thread_local! {
    static ACTIVE_CAPTURE: RefCell<Option<ActiveCapture>> = const { RefCell::new(None) };
    static CAPTURE_BUFFERS: RefCell<Option<CaptureBuffers>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct CaptureBuffers {
    pcm: Vec<f32>,
    chunks: Vec<Vec<u8>>,
}

/// Stops the mic and disconnects the graph when dropped. Owns the audio
/// callback closure, so dropping it also unregisters the listener.
struct ActiveCapture {
    stream: web_sys::MediaStream,
    context: web_sys::AudioContext,
    source: web_sys::MediaStreamAudioSourceNode,
    processor: web_sys::ScriptProcessorNode,
    listener: Option<wasm_bindgen::closure::Closure<dyn FnMut(web_sys::AudioProcessingEvent)>>,
}

impl Drop for ActiveCapture {
    fn drop(&mut self) {
        self.processor.set_onaudioprocess(None);
        self.listener = None;
        let _ = self.source.disconnect();
        let _ = self.processor.disconnect();
        let _ = self.context.close();
        stop_stream_tracks(&self.stream);
    }
}

/// Releases the OS-level capture (enabled=false only mutes — the mic
/// indicator would stay on).
fn stop_stream_tracks(stream: &web_sys::MediaStream) {
    let tracks = stream.get_audio_tracks();
    for index in 0..tracks.length() {
        if let Ok(track) = tracks.get(index).dyn_into::<web_sys::MediaStreamTrack>() {
            track.stop();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The record button.
    Idle,
    /// The microphone is being opened; nothing is recorded yet.
    Starting,
    Recording,
    /// Stop was pressed; the running native call is not interruptible.
    Finishing,
}

enum StartFailure {
    Timeout,
    Other(String),
}

/// One started session: its signals and the handles it reports through.
/// `run` is the generation the session was started in; a newer start or a
/// disposed tab makes every later step of this one a no-op.
struct Session {
    run: u64,
    generation: RwSignal<u64>,
    phase: RwSignal<Phase>,
    live_text: RwSignal<String>,
    stop_requested: RwSignal<bool>,
    disposed: Callback<(), bool>,
    audio_state: RwSignal<AudioState>,
    status_text: RwSignal<Option<String>>,
    error_message: RwSignal<Option<String>>,
    error_title: RwSignal<Option<String>>,
    on_text_extracted: Callback<String>,
    timing: RecordTiming,
    i18n: leptos_i18n::I18nContext<crate::i18n::Locale>,
}

impl Session {
    /// Read after every `await` of the session, before any signal read.
    fn alive(&self) -> bool {
        !self.disposed.run(()) && self.generation.get_untracked() == self.run
    }
}

#[component]
pub fn RecordPanel(
    disposed: Callback<(), bool>,
    on_text_extracted: Callback<String>,
    on_error: Callback<String>,
    /// Signals for the shared transcription state (parent tab owns them).
    audio_state: RwSignal<AudioState>,
    status_text: RwSignal<Option<String>>,
    error_message: RwSignal<Option<String>>,
    error_title: RwSignal<Option<String>>,
    #[prop(optional)] timing: RecordTiming,
) -> impl IntoView {
    let i18n = use_i18n();
    let phase = RwSignal::new(Phase::Idle);
    let secs = RwSignal::new(0_u32);
    let live_text = RwSignal::new(String::new());
    let generation = RwSignal::new(0_u64);
    let stop_requested = RwSignal::new(false);
    let backend = RwSignal::new(None);

    let stop_ctx = TranscribeContext {
        audio_state,
        status_text,
        error_message,
        disposed: StoredValue::new(()),
        stale_run: None,
    };

    let on_start = Callback::new(move |_: leptos::ev::MouseEvent| {
        error_message.set(None);
        error_title.set(None);
        secs.set(0);
        live_text.set(String::new());
        stop_requested.set(false);
        backend.set(None);
        generation.try_update(|value| *value += 1);
        let run = generation.get_untracked();
        phase.set(Phase::Starting);
        let session = Session {
            run,
            generation,
            phase,
            live_text,
            stop_requested,
            disposed,
            audio_state,
            status_text,
            error_message,
            error_title,
            on_text_extracted,
            timing,
            i18n,
        };
        spawn_local(async move {
            // Decided at the press, not on mount.
            let native = crate::core::device_ai::available(
                crate::core::device_ai::Feature::SpeechRecognition,
            )
            .await;
            if !session.alive() {
                return;
            }
            match Backend::choose(native) {
                Backend::Native => run_native_session(session).await,
                Backend::Whisper => start_whisper(session, secs).await,
            }
        });
    });

    let on_stop = Callback::new(move |_: leptos::ev::MouseEvent| {
        if phase.get_untracked() != Phase::Recording {
            return;
        }
        stop_requested.set(true);
        phase.set(Phase::Finishing);
        if backend.get_untracked() == Some(Backend::Whisper) {
            // Whisper chunks are in memory already: transcribe them now.
            phase.set(Phase::Idle);
            let chunks = stop_recording();
            transcribe_recorded(
                i18n,
                chunks,
                stop_ctx.clone(),
                disposed,
                on_text_extracted,
                on_error,
            );
        }
    });

    view! {
        <div class="space-y-2" data-testid="words-record-panel">
            <Text size=TextSize::Small variant=TypographyVariant::Muted>
                {t!(i18n, words.audio.long_record_hint)}
            </Text>
            {move || match phase.get() {
                Phase::Idle => view! {
                    <Button variant=ButtonVariant::Olive on_click=on_start test_id="words-record-btn">
                        {t!(i18n, words.audio.record_start)}
                    </Button>
                }
                .into_any(),
                Phase::Starting => view! {
                    <div class="flex items-center gap-3">
                        <span class="spinner spinner-sm"></span>
                        <Text size=TextSize::Default variant=TypographyVariant::Muted>
                            {t!(i18n, words.audio.record_starting)}
                        </Text>
                    </div>
                }
                .into_any(),
                Phase::Recording => view! {
                    <div class="flex items-center gap-3">
                        <span class="spinner spinner-sm"></span>
                        <Text size=TextSize::Default variant=TypographyVariant::Muted>
                            {move || {
                                i18n.get_keys()
                                    .words()
                                    .audio()
                                    .recording_secs()
                                    .inner()
                                    .to_string()
                                    .replacen("{}", &secs.get().to_string(), 1)
                            }}
                        </Text>
                        <Button variant=ButtonVariant::Olive on_click=on_stop test_id="words-record-stop-btn">
                            {t!(i18n, words.audio.record_stop)}
                        </Button>
                    </div>
                }
                .into_any(),
                Phase::Finishing => view! {
                    <div class="flex items-center gap-3">
                        <span class="spinner spinner-sm"></span>
                        <Text size=TextSize::Default variant=TypographyVariant::Muted>
                            {t!(i18n, words.audio.record_finishing)}
                        </Text>
                    </div>
                }
                .into_any(),
            }}
            {move || {
                let text = live_text.get();
                (!text.is_empty()).then(|| {
                    view! {
                        <Text size=TextSize::Small variant=TypographyVariant::Muted>
                            {text}
                        </Text>
                    }
                })
            }}
        </div>
    }
}

/// The native session: one-shot recognizer calls until stop, a permission
/// refusal or three failures in a row. The text reaches the receiver once.
async fn run_native_session(session: Session) {
    session.phase.set(Phase::Recording);
    let mut state = SessionState::default();
    loop {
        let outcome = asr_provider::recognize_live_via_device_ai().await;
        if !session.alive() {
            return;
        }
        state.stop_requested = session.stop_requested.get_untracked();
        let failed = matches!(outcome, LiveOutcome::Failed(_));
        let step = state.on_segment(segment_of(outcome));
        session.live_text.set(state.text());
        match step {
            Step::Continue if failed => {
                gloo_timers::future::TimeoutFuture::new(
                    state.retry_pause_ms(session.timing.retry_base_ms),
                )
                .await;
                if !session.alive() {
                    return;
                }
            },
            Step::Continue => {},
            Step::Finish => {
                deliver(&session, state.text());
                return;
            },
            Step::Fail(error) => {
                fail(&session, error);
                return;
            },
        }
    }
}

fn segment_of(outcome: LiveOutcome) -> Segment {
    match outcome {
        LiveOutcome::Text(text) => Segment::Text(text),
        LiveOutcome::NoSpeech => Segment::NoSpeech,
        LiveOutcome::PermissionRequired(reason) => Segment::PermissionRequired(reason),
        LiveOutcome::Failed(reason) => Segment::Failed(reason),
    }
}

/// Hands the session text to the receiver; silence is reported as such.
fn deliver(session: &Session, text: String) {
    let i18n = session.i18n;
    if text.trim().is_empty() {
        session.audio_state.set(AudioState::Error);
        session.error_title.set(None);
        session.error_message.set(Some(
            i18n.get_keys()
                .words()
                .audio()
                .no_speech()
                .inner()
                .to_string(),
        ));
    } else {
        session.audio_state.set(AudioState::Ready);
        session.status_text.set(None);
        session.on_text_extracted.run(text);
    }
    session.phase.set(Phase::Idle);
}

/// Ends the session before the user asked for it. Text heard so far is not
/// lost; the reason is shown as text, so the button is never silently dead.
fn fail(session: &Session, error: StartError) {
    let i18n = session.i18n;
    let (title, reason) = match error {
        StartError::Permission(reason) => (
            i18n.get_keys()
                .words()
                .audio()
                .record_permission_required()
                .inner()
                .to_string(),
            reason,
        ),
        StartError::Unavailable(reason) => (
            i18n.get_keys()
                .words()
                .audio()
                .live_unavailable()
                .inner()
                .to_string(),
            reason,
        ),
    };
    let heard = session.live_text.get_untracked();
    if !heard.trim().is_empty() {
        session.on_text_extracted.run(heard);
    }
    session.audio_state.set(AudioState::Idle);
    session.error_title.set(Some(title));
    let reason = if reason.trim().is_empty() {
        i18n.get_keys()
            .words()
            .audio()
            .transcription_failed()
            .inner()
            .to_string()
    } else {
        reason
    };
    session.error_message.set(Some(reason));
    session.phase.set(Phase::Idle);
}

/// Opens the microphone and starts the Whisper capture.
async fn start_whisper(session: Session, secs: RwSignal<u32>) {
    info!("Record start: Whisper session, opening the microphone");
    match open_capture(session.timing.start_timeout_ms).await {
        Ok(active) => {
            if !session.alive() {
                return;
            }
            install_capture(active);
            session.phase.set(Phase::Recording);
            tick_seconds(session.phase, secs, session.disposed);
        },
        Err(error) => {
            if !session.alive() {
                return;
            }
            let i18n = session.i18n;
            let reason = match error {
                StartFailure::Timeout => i18n
                    .get_keys()
                    .words()
                    .audio()
                    .record_start_timeout()
                    .inner()
                    .to_string(),
                StartFailure::Other(reason) => reason,
            };
            session.error_title.set(Some(
                i18n.get_keys()
                    .words()
                    .audio()
                    .record_start_failed()
                    .inner()
                    .to_string(),
            ));
            session.error_message.set(Some(reason));
            session.phase.set(Phase::Idle);
        },
    }
}

/// Seconds ticker of the recording status line; ends with the recording.
fn tick_seconds(phase: RwSignal<Phase>, secs: RwSignal<u32>, disposed: Callback<(), bool>) {
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(1_000).await;
            if disposed.run(()) || phase.get_untracked() != Phase::Recording {
                return;
            }
            secs.update(|value| *value += 1);
        }
    });
}

/// Stops the capture and returns the recorded WAV chunks.
fn stop_recording() -> Vec<Vec<u8>> {
    ACTIVE_CAPTURE.with(|slot| *slot.borrow_mut() = None); // Drop = mic off
    CAPTURE_BUFFERS.with(|slot| {
        let Some(buffers) = &mut *slot.borrow_mut() else {
            return Vec::new();
        };
        let tail = std::mem::take(&mut buffers.pcm);
        let mut chunks = std::mem::take(&mut buffers.chunks);
        if !tail.is_empty() {
            chunks.push(encode_wav_s16_mono(&tail, TARGET_RATE));
        }
        chunks
    })
}

fn install_capture(active: ActiveCapture) {
    ACTIVE_CAPTURE.with(|slot| *slot.borrow_mut() = Some(active));
    CAPTURE_BUFFERS.with(|slot| *slot.borrow_mut() = Some(CaptureBuffers::default()));
}

/// Opens the microphone. The permission prompt is the user's time, so the
/// request is bounded by `timeout_ms`: a stream that arrives after the bound
/// is released at once, or the mic indicator would stay on with no owner.
/// Every step is logged: a start that hangs must never be a silent button.
async fn open_capture(timeout_ms: u32) -> Result<ActiveCapture, StartFailure> {
    let window = web_sys::window().ok_or_else(|| StartFailure::Other("No window".into()))?;
    let media_devices = match window.navigator().media_devices() {
        Ok(devices) => devices,
        Err(_) => {
            info!("Record start: no media devices in this context");
            return Err(StartFailure::Other(
                "No media devices in this context".to_string(),
            ));
        },
    };
    let constraints = web_sys::MediaStreamConstraints::new();
    constraints.set_audio_bool(true);
    let promise = match media_devices.get_user_media_with_constraints(&constraints) {
        Ok(promise) => promise,
        Err(e) => {
            info!("Record start: getUserMedia call failed: {e:?}");
            return Err(StartFailure::Other(format!(
                "Microphone access failed: {e:?}"
            )));
        },
    };
    info!("Record start: waiting for the microphone stream");
    let stream: web_sys::MediaStream = match futures::future::select(
        Box::pin(JsFuture::from(promise)),
        gloo_timers::future::TimeoutFuture::new(timeout_ms),
    )
    .await
    {
        futures::future::Either::Left((result, _)) => match result {
            Ok(stream) => stream.unchecked_into(),
            Err(e) => {
                info!("Record start: getUserMedia rejected: {e:?}");
                return Err(StartFailure::Other(format!(
                    "Microphone access denied: {e:?}"
                )));
            },
        },
        futures::future::Either::Right((_, late)) => {
            info!("Record start: getUserMedia did not answer within {timeout_ms} ms");
            // The promise is still alive: a late stream must not leak.
            spawn_local(async move {
                if let Ok(stream) = late.await {
                    stop_stream_tracks(&stream.unchecked_into::<web_sys::MediaStream>());
                    info!("Record start: late microphone stream released");
                }
            });
            return Err(StartFailure::Timeout);
        },
    };
    info!("Record start: microphone stream granted");

    // Any failure from here on must release the mic tracks: ActiveCapture
    // does not exist yet, so its Drop will not run.
    let options = web_sys::AudioContextOptions::new();
    options.set_sample_rate(TARGET_RATE as f32);
    let context = match web_sys::AudioContext::new_with_context_options(&options) {
        Ok(context) => context,
        Err(e) => {
            stop_stream_tracks(&stream);
            return Err(StartFailure::Other(format!("AudioContext failed: {e:?}")));
        },
    };
    let source = match context.create_media_stream_source(&stream) {
        Ok(source) => source,
        Err(e) => {
            stop_stream_tracks(&stream);
            return Err(StartFailure::Other(format!("Audio source failed: {e:?}")));
        },
    };
    let processor = match context
        .create_script_processor_with_buffer_size_and_number_of_input_channels_and_number_of_output_channels(
            4096,
            1,
            1,
        ) {
        Ok(processor) => processor,
        Err(e) => {
            stop_stream_tracks(&stream);
            return Err(StartFailure::Other(format!("Audio processor failed: {e:?}")));
        },
    };

    // PCM accumulation + chunk pre-encoding for the whole capture lifetime.
    let listener = wasm_bindgen::closure::Closure::wrap(Box::new(
        move |event: web_sys::AudioProcessingEvent| {
            // A failed buffer read skips this callback tick instead of
            // trapping the whole app (panics in audio callbacks are fatal).
            let Some(input) = event.input_buffer().ok() else {
                return;
            };
            // The processor is mono (single input channel) — take channel 0.
            let frame = input.get_channel_data(0).unwrap_or_default();
            CAPTURE_BUFFERS.with(|slot| {
                let Some(buffers) = &mut *slot.borrow_mut() else {
                    return;
                };
                buffers.pcm.extend_from_slice(&frame);
                let chunk_samples = (CHUNK_SECONDS * f64::from(TARGET_RATE)).ceil() as usize;
                while buffers.pcm.len() >= chunk_samples {
                    let chunk: Vec<f32> = buffers.pcm.drain(..chunk_samples).collect();
                    buffers
                        .chunks
                        .push(encode_wav_s16_mono(&chunk, TARGET_RATE));
                }
            });
        },
    )
        as Box<dyn FnMut(web_sys::AudioProcessingEvent)>);
    processor.set_onaudioprocess(Some(listener.as_ref().unchecked_ref()));

    Ok(ActiveCapture {
        stream,
        context,
        source,
        processor,
        listener: Some(listener),
    })
}

/// Transcribes the recorded chunks and delivers the joined text to the
/// transcript screen. Reuses the shared chunk loop — the same semantics as
/// the file path (progress per fragment, silent chunks skipped, fail-fast
/// with the fragment number).
fn transcribe_recorded(
    i18n: leptos_i18n::I18nContext<crate::i18n::Locale>,
    chunks: Vec<Vec<u8>>,
    ctx: TranscribeContext,
    disposed: Callback<(), bool>,
    on_text_extracted: Callback<String>,
    on_error: Callback<String>,
) {
    let mut chunk_queue = std::collections::VecDeque::from(chunks);
    let ctx = std::rc::Rc::new(ctx);
    let ctx_for_cancel = ctx.clone();
    let ctx_for_fragment = ctx.clone();
    let ctx_for_recognize = ctx.clone();
    spawn_local(async move {
        let next_chunk = move || {
            chunk_queue
                .pop_front()
                .map(|wav_bytes| Ok(WavChunk { wav_bytes }))
        };
        let is_cancelled = move || disposed.run(()) || ctx_for_cancel.is_stale();
        let on_fragment = move |fragment: u32| {
            if !ctx_for_fragment.is_stale() {
                ctx_for_fragment.status_text.set(Some(
                    i18n.get_keys()
                        .words()
                        .audio()
                        .fragment_progress()
                        .inner()
                        .to_string()
                        .replacen("{}", &fragment.to_string(), 1),
                ));
            }
        };
        let recognize = move |wav_bytes: Vec<u8>| {
            let ctx = ctx_for_recognize.clone();
            async move { transcribe_wav_bytes(&wav_bytes, &ctx).await }
        };

        let result = run_chunk_loop(next_chunk, is_cancelled, on_fragment, recognize).await;

        if disposed.run(()) {
            return;
        }
        match result {
            Ok(text) if text.trim().is_empty() => {
                ctx.audio_state.set(AudioState::Error);
                ctx.error_message.set(Some(
                    i18n.get_keys()
                        .words()
                        .audio()
                        .no_speech()
                        .inner()
                        .to_string(),
                ));
            },
            Ok(text) => {
                ctx.audio_state.set(AudioState::Ready);
                ctx.status_text.set(None);
                on_text_extracted.run(text);
            },
            Err((fragment, reason)) => {
                let message = i18n
                    .get_keys()
                    .words()
                    .audio()
                    .interrupted_on_fragment()
                    .inner()
                    .to_string()
                    .replacen("{}", &fragment.to_string(), 1)
                    .replacen("{}", &reason, 1);
                ctx.audio_state.set(AudioState::Error);
                ctx.error_message.set(Some(message.clone()));
                on_error.run(message);
            },
        }
    });
}
