// Record panel of the audio tab (uwuwu#3225): one button, one session.
//
// The backend is chosen at the press. With a native recognizer the session
// is a loop of one-shot `speech_recognize` calls (the plugin has no stop
// command, see `record_session.rs`). Without one the session is the
// long-form microphone capture of `record_capture.rs`, transcribed by
// Whisper through `record_transcribe.rs`. Browser-only module.
use leptos::prelude::*;
use leptos::task::spawn_local;
use tracing::info;

use super::asr_provider::{self, LiveOutcome};
use super::audio_transcribe::{AudioState, TranscribeContext};
use super::record_capture::{StartFailure, start_capture, stop_recording};
use super::record_session::{Backend, RecordTiming, Segment, SessionState, StartError, Step};
use super::record_transcribe::transcribe_recorded;
use crate::i18n::{t, use_i18n};
use crate::ui_components::{Button, ButtonVariant, Text, TextSize, TypographyVariant};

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

/// One started session: its signals and the handles it reports through.
/// `run` is the generation the session was started in; a newer start or a
/// disposed tab makes every later step of this one a no-op.
struct Session {
    run: u64,
    generation: RwSignal<u64>,
    phase: RwSignal<Phase>,
    /// Seconds of the recording status line.
    secs: RwSignal<u32>,
    live_text: RwSignal<String>,
    stop_requested: RwSignal<bool>,
    disposed: std::sync::Arc<std::sync::atomic::AtomicBool>,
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
    /// A disposed owner reads as not alive instead of panicking. The flag
    /// is read directly: a `Callback::run` panics on a disposed owner
    /// whatever its body does.
    fn alive(&self) -> bool {
        !self.disposed.load(std::sync::atomic::Ordering::SeqCst)
            && self.generation.try_get_untracked() == Some(self.run)
    }
}

#[component]
pub fn RecordPanel(
    /// Set when the tab unmounts; polled after every await, so a plain
    /// flag, never a reactive value.
    disposed: std::sync::Arc<std::sync::atomic::AtomicBool>,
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

    let disposed_for_start = disposed.clone();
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
            secs,
            live_text,
            stop_requested,
            disposed: disposed_for_start.clone(),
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
            let chosen = Backend::choose(native);
            // «Stop» branches on this: a native call is waited for, a Whisper
            // capture is transcribed at once.
            let _ = backend.try_set(Some(chosen));
            match chosen {
                Backend::Native => run_native_session(session).await,
                Backend::Whisper => start_whisper(session).await,
            }
        });
    });

    let on_stop = Callback::new(move |_: leptos::ev::MouseEvent| {
        if phase.get_untracked() != Phase::Recording {
            return;
        }
        stop_requested.set(true);
        if backend.get_untracked() == Some(Backend::Whisper) {
            // Whisper chunks are in memory already: transcribe them now.
            phase.set(Phase::Idle);
            let chunks = stop_recording();
            transcribe_recorded(
                i18n,
                chunks,
                stop_ctx.clone(),
                disposed.clone(),
                on_text_extracted,
                on_error,
            );
        } else {
            // The running native call is not interruptible: wait for it.
            phase.set(Phase::Finishing);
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
    tick_seconds(session.phase, session.secs, session.disposed.clone());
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
                // Stop pressed during the pause: no new uninterruptible call.
                if session.stop_requested.get_untracked() {
                    deliver(&session, state.text());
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
async fn start_whisper(session: Session) {
    info!("Record start: Whisper session, opening the microphone");
    match start_capture(session.timing.start_timeout_ms).await {
        Ok(()) => {
            if !session.alive() {
                // The tab is gone: the open microphone must not outlive it.
                stop_recording();
                return;
            }
            session.phase.set(Phase::Recording);
            tick_seconds(session.phase, session.secs, session.disposed.clone());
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
fn tick_seconds(
    phase: RwSignal<Phase>,
    secs: RwSignal<u32>,
    disposed: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(1_000).await;
            if disposed.load(std::sync::atomic::Ordering::SeqCst)
                || phase.try_get_untracked() != Some(Phase::Recording)
            {
                return;
            }
            {
                let _ = secs.try_update(|value| *value += 1);
            }
        }
    });
}
