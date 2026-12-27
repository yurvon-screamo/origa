//! Decision core of one long record session (uwuwu#3225).
//!
//! The native recognizer of the device-ai plugin is one-shot: a call ends
//! when the speaker pauses, and the plugin has no stop command. A session
//! is therefore a loop of such calls, and every outcome is mapped here, in
//! a pure function: the panel only renders the decision. Compiles on every
//! platform; no UI, no platform APIs.

use super::audio_chunks::join_chunk_texts;

/// Where the session records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "read by the wasm-only record panel")
)]
pub(super) enum Backend {
    /// Loop of one-shot native recognizer calls.
    Native,
    /// Microphone capture through WebAudio, transcribed by Whisper.
    Whisper,
}

impl Backend {
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "called by the wasm-only record panel")
    )]
    pub(super) fn choose(native_available: bool) -> Self {
        if native_available {
            Self::Native
        } else {
            Self::Whisper
        }
    }
}

/// Outcome of one native recognizer call.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "read by the wasm-only record panel")
)]
pub(super) enum Segment {
    Text(String),
    /// The call ended on silence before any speech.
    NoSpeech,
    /// The platform lacks the microphone permission and asks for it; the
    /// string is the platform's reason.
    PermissionRequired(String),
    /// Any other refusal of the call; the string is the platform's reason.
    Failed(String),
}

/// Why a session stops before the user asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "read by the wasm-only record panel")
)]
pub(super) enum StartError {
    /// The string is the platform's reason.
    Permission(String),
    Unavailable(String),
}

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "read by the wasm-only record panel")
)]
pub(super) enum Step {
    Continue,
    /// The session is over; [`SessionState::text`] is the result.
    Finish,
    Fail(StartError),
}

/// Consecutive failed calls that end the session as unavailable.
const MAX_FAILURES: u32 = 3;

/// Durations of the record panel. Production uses the defaults; tests
/// shorten them.
#[derive(Clone, Copy)]
pub(super) struct RecordTiming {
    /// Bound on the microphone request, permission prompt included.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "read by the wasm-only record panel")
    )]
    pub start_timeout_ms: u32,
    /// First pause before a repeated native call; it doubles per failure.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "read by the wasm-only record panel")
    )]
    pub retry_base_ms: u32,
}

impl Default for RecordTiming {
    fn default() -> Self {
        Self {
            start_timeout_ms: 30_000,
            retry_base_ms: 2_000,
        }
    }
}

#[derive(Default)]
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "read by the wasm-only record panel")
)]
pub(super) struct SessionState {
    pub stop_requested: bool,
    failures: u32,
    segments: Vec<String>,
}

impl SessionState {
    /// Folds one call outcome into the session decision.
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "called by the wasm-only record panel")
    )]
    pub(super) fn on_segment(&mut self, segment: Segment) -> Step {
        match segment {
            Segment::Text(text) => {
                self.segments.push(text);
                self.failures = 0;
                if self.stop_requested {
                    Step::Finish
                } else {
                    Step::Continue
                }
            },
            Segment::NoSpeech => {
                if self.stop_requested {
                    Step::Finish
                } else {
                    Step::Continue
                }
            },
            // The permission dialog on screen is the user's move, not a
            // recognizer failure: ask once, let the next press retry.
            Segment::PermissionRequired(reason) => Step::Fail(StartError::Permission(reason)),
            Segment::Failed(_) if self.stop_requested => Step::Finish,
            Segment::Failed(reason) => {
                self.failures = self.failures.saturating_add(1);
                if self.failures >= MAX_FAILURES {
                    Step::Fail(StartError::Unavailable(reason))
                } else {
                    Step::Continue
                }
            },
        }
    }

    /// Pause before the next call after a failure: the pause doubles with
    /// each consecutive failure (base, 2 × base, …).
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "called by the wasm-only record panel")
    )]
    pub(super) fn retry_pause_ms(&self, base_ms: u32) -> u32 {
        base_ms.saturating_mul(1_u32 << self.failures.saturating_sub(1).min(16))
    }

    /// The session text: segments joined the way Whisper chunks are.
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "called by the wasm-only record panel")
    )]
    pub(super) fn text(&self) -> String {
        join_chunk_texts(&self.segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recording() -> SessionState {
        SessionState::default()
    }

    fn stopping() -> SessionState {
        SessionState {
            stop_requested: true,
            ..Default::default()
        }
    }

    #[test]
    fn backend_follows_native_availability() {
        assert_eq!(Backend::choose(true), Backend::Native);
        assert_eq!(Backend::choose(false), Backend::Whisper);
    }

    #[test]
    fn text_is_appended_until_stop() {
        let mut state = recording();
        assert_eq!(
            state.on_segment(Segment::Text("私は".into())),
            Step::Continue
        );
        assert_eq!(
            state.on_segment(Segment::Text("本を読む".into())),
            Step::Continue
        );
        assert_eq!(state.text(), "私は本を読む");
    }

    #[test]
    fn text_after_stop_finishes_the_session() {
        let mut state = stopping();
        assert_eq!(
            state.on_segment(Segment::Text("本を読む".into())),
            Step::Finish
        );
        assert_eq!(state.text(), "本を読む");
    }

    #[test]
    fn silence_inside_a_lesson_continues() {
        let mut state = recording();
        assert_eq!(state.on_segment(Segment::NoSpeech), Step::Continue);
    }

    #[test]
    fn silence_after_stop_finishes() {
        assert_eq!(stopping().on_segment(Segment::NoSpeech), Step::Finish);
    }

    #[test]
    fn failure_after_stop_finishes_with_what_was_heard() {
        let mut state = stopping();
        state.segments.push("聞いた".into());
        assert_eq!(
            state.on_segment(Segment::Failed("boom".into())),
            Step::Finish
        );
        assert_eq!(state.text(), "聞いた");
    }

    #[test]
    fn permission_refusal_fails_at_once_without_counting() {
        let mut state = recording();
        assert_eq!(
            state.on_segment(Segment::PermissionRequired("mic".into())),
            Step::Fail(StartError::Permission("mic".into()))
        );
    }

    #[test]
    fn failure_pause_doubles_per_consecutive_failure() {
        let mut state = recording();
        assert_eq!(
            state.on_segment(Segment::Failed("a".into())),
            Step::Continue
        );
        assert_eq!(state.retry_pause_ms(2_000), 2_000);
        assert_eq!(
            state.on_segment(Segment::Failed("b".into())),
            Step::Continue
        );
        assert_eq!(state.retry_pause_ms(2_000), 4_000);
        assert_eq!(state.text(), "");
    }

    #[test]
    fn third_failure_in_a_row_ends_the_session_as_unavailable() {
        let mut state = recording();
        assert_eq!(
            state.on_segment(Segment::Failed("a".into())),
            Step::Continue
        );
        assert_eq!(
            state.on_segment(Segment::Failed("b".into())),
            Step::Continue
        );
        assert_eq!(
            state.on_segment(Segment::Failed("last".into())),
            Step::Fail(StartError::Unavailable("last".into()))
        );
    }

    #[test]
    fn heard_text_resets_the_failure_count() {
        let mut state = recording();
        assert_eq!(
            state.on_segment(Segment::Failed("a".into())),
            Step::Continue
        );
        assert_eq!(
            state.on_segment(Segment::Failed("b".into())),
            Step::Continue
        );
        assert_eq!(
            state.on_segment(Segment::Text("はい".into())),
            Step::Continue
        );
        assert_eq!(
            state.on_segment(Segment::Failed("c".into())),
            Step::Continue
        );
        assert_eq!(state.retry_pause_ms(2_000), 2_000);
    }

    #[test]
    fn japanese_segments_join_without_a_space() {
        let mut state = recording();
        state.on_segment(Segment::Text("私は本を".into()));
        state.on_segment(Segment::Text("読みます".into()));
        assert_eq!(state.text(), "私は本を読みます");
    }

    #[test]
    fn latin_boundary_gets_a_space() {
        let mut state = recording();
        state.on_segment(Segment::Text("私は本を".into()));
        state.on_segment(Segment::Text("read books".into()));
        assert_eq!(state.text(), "私は本を read books");
    }
}
