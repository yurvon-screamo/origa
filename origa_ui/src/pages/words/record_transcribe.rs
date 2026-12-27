//! Transcription of the recorded microphone chunks (uwuwu#3225): the
//! shared chunk loop over WAV chunks, the same semantics as the file path.
use leptos::prelude::*;
use leptos::task::spawn_local;

use super::audio_chunks::WavChunk;
use super::audio_transcribe::{
    AudioState, TranscribeContext, run_chunk_loop, transcribe_wav_bytes,
};

/// Transcribes the recorded chunks and delivers the joined text to the
/// transcript screen. Reuses the shared chunk loop — the same semantics as
/// the file path (progress per fragment, silent chunks skipped, fail-fast
/// with the fragment number).
pub(super) fn transcribe_recorded(
    i18n: leptos_i18n::I18nContext<crate::i18n::Locale>,
    chunks: Vec<Vec<u8>>,
    ctx: TranscribeContext,
    disposed: std::sync::Arc<std::sync::atomic::AtomicBool>,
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
        let flag = disposed.clone();
        let is_cancelled =
            move || flag.load(std::sync::atomic::Ordering::SeqCst) || ctx_for_cancel.is_stale();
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

        if disposed.load(std::sync::atomic::Ordering::SeqCst) {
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
