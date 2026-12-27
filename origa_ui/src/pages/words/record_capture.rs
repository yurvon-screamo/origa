// Microphone capture of the record panel (uwuwu#3225, long capture AU-3):
// WebAudio records mono PCM at a 16 kHz AudioContext (the browser resamples
// the mic input), 30-second chunks are encoded to WAV while recording, so
// memory grows ~1 MB per chunk. MediaRecorder is deliberately not used —
// its webm/opus output has no decoder in the stack. Browser-only module.
//
// Capture state lives in thread_locals (the pattern of the cached Whisper
// model): the UI callbacks are Send-gated, and Rc handles are not.
use std::cell::RefCell;

use leptos::task::spawn_local;
use tracing::info;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use super::audio_chunks::encode_wav_s16_mono;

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

/// Why the microphone could not be opened.
pub(super) enum StartFailure {
    /// The request did not answer within the bound.
    Timeout,
    Other(String),
}

/// Stops the capture and returns the recorded WAV chunks.
pub(super) fn stop_recording() -> Vec<Vec<u8>> {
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

/// Opens the microphone and makes it the active capture. The permission prompt is the user's time, so the
/// request is bounded by `timeout_ms`: a stream that arrives after the bound
/// is released at once, or the mic indicator would stay on with no owner.
/// Every step is logged: a start that hangs must never be a silent button.
pub(super) async fn start_capture(timeout_ms: u32) -> Result<(), StartFailure> {
    info!("Record start: waiting for the microphone stream");
    let promise = request_microphone()?;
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
    // A failed graph must release the mic tracks: ActiveCapture does not
    // exist yet, so its Drop will not run.
    match build_graph(&stream) {
        Ok(active) => {
            ACTIVE_CAPTURE.with(|slot| *slot.borrow_mut() = Some(active));
            CAPTURE_BUFFERS.with(|slot| *slot.borrow_mut() = Some(CaptureBuffers::default()));
            Ok(())
        },
        Err(reason) => {
            stop_stream_tracks(&stream);
            Err(StartFailure::Other(reason))
        },
    }
}

/// Starts the microphone request; the platform string names a refusal.
fn request_microphone() -> Result<js_sys::Promise, StartFailure> {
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
    media_devices
        .get_user_media_with_constraints(&constraints)
        .map_err(|e| {
            info!("Record start: getUserMedia call failed: {e:?}");
            StartFailure::Other(format!("Microphone access failed: {e:?}"))
        })
}

/// The WebAudio graph over a granted stream: a mono script processor that
/// accumulates PCM and pre-encodes WAV chunks.
fn build_graph(stream: &web_sys::MediaStream) -> Result<ActiveCapture, String> {
    let options = web_sys::AudioContextOptions::new();
    options.set_sample_rate(TARGET_RATE as f32);
    let context = web_sys::AudioContext::new_with_context_options(&options)
        .map_err(|e| format!("AudioContext failed: {e:?}"))?;
    let source = context
        .create_media_stream_source(stream)
        .map_err(|e| format!("Audio source failed: {e:?}"))?;
    let processor = context
        .create_script_processor_with_buffer_size_and_number_of_input_channels_and_number_of_output_channels(
            4096,
            1,
            1,
        )
        .map_err(|e| format!("Audio processor failed: {e:?}"))?;
    let listener = pcm_listener();
    processor.set_onaudioprocess(Some(listener.as_ref().unchecked_ref()));
    Ok(ActiveCapture {
        stream: stream.clone(),
        context,
        source,
        processor,
        listener: Some(listener),
    })
}

/// PCM accumulation + chunk pre-encoding for the whole capture lifetime.
fn pcm_listener() -> wasm_bindgen::closure::Closure<dyn FnMut(web_sys::AudioProcessingEvent)> {
    wasm_bindgen::closure::Closure::wrap(Box::new(move |event: web_sys::AudioProcessingEvent| {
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
    }))
}
