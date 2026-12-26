//! Platform capability matrix (P-1): what capture features are available
//! per platform, with Sentry observability for silent degradations.
//!
//! The macOS microphone (#570) is the poster child: the button was hidden
//! because the capabilities query resolved unavailable, but no error was
//! ever surfaced. Every "quietly unavailable" resolution now emits a
//! Sentry event so regressions are visible without a real device.

use crate::core::device_ai::{self, Feature};
use crate::core::platform::platform_name;

/// What the words-capture flow can do on this platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureCapabilities {
    pub platform: String,
    pub live_microphone: bool,
    pub native_file_asr: bool,
    pub native_ocr: bool,
    pub camera_capture: bool,
    pub native_picker: bool,
}

impl CaptureCapabilities {
    /// Queries the runtime and emits a Sentry event for every unavailable
    /// feature (the #570 observability requirement).
    pub async fn detect() -> Self {
        let platform = platform_name();

        let speech = device_ai::available(Feature::SpeechRecognition).await;
        let ocr = device_ai::available(Feature::TextRecognition).await;

        let caps = Self {
            live_microphone: speech,
            native_file_asr: speech,
            native_ocr: ocr,
            camera_capture: matches!(platform.as_str(), "android" | "ios"),
            native_picker: crate::core::file_picker::is_available(),
            platform: platform.clone(),
        };

        caps.report_degradations();
        caps
    }

    /// Emits the start-time degradation events. Native ASR/OCR unavailable
    /// on a platform that expects them is ONE event naming the unavailable
    /// features and the reason the device-ai resolution gave (uwuwu#3088:
    /// one event per feature carried no cause, and an iOS regression could
    /// not be diagnosed from Sentry). The native picker keeps its own event.
    ///
    /// `tracing::error!` rides the `tracing_console` layer (console.error +
    /// direct captureException, ADR-036) as an actual event; breadcrumbs
    /// alone never surface without a later capture.
    fn report_degradations(&self) {
        if expects_native_ai(&self.platform) {
            let features = [
                ("live_microphone", self.live_microphone),
                ("native_file_asr", self.native_file_asr),
                ("native_ocr", self.native_ocr),
            ]
            .into_iter()
            .filter(|(_, available)| !available)
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
            if !features.is_empty() {
                tracing::error!(
                    platform = %self.platform,
                    "capture capability unavailable on a platform that expects it: features={} {}",
                    features.join(","),
                    degradation_reason()
                );
            }
        }
        if !self.native_picker && matches!(self.platform.as_str(), "windows" | "macos" | "linux") {
            tracing::error!(
                feature = "native_picker",
                platform = %self.platform,
                "capture capability unavailable on a platform that expects it"
            );
        }
    }
}

/// The `reason=` field of the degradation event, from the last device-ai
/// resolution: `not_tauri` (no bridge), `query_failed:<text>` (the query
/// was rejected or timed out) or `reported:false(<false plugin keys>)
/// raw=<excerpt>` (the plugin answered with those features off).
fn degradation_reason() -> String {
    use device_ai::Resolution;
    match device_ai::last_resolution() {
        None => "reason=unresolved".to_owned(),
        Some(Resolution::NotTauri) => "reason=not_tauri".to_owned(),
        Some(Resolution::QueryFailed(e)) => format!("reason=query_failed:{e}"),
        Some(Resolution::Reported {
            speech,
            ocr,
            raw_excerpt,
        }) => {
            let mut false_keys = Vec::new();
            if !speech {
                false_keys.push("speechRecognition");
            }
            if !ocr {
                false_keys.push("textRecognition");
            }
            if false_keys.is_empty() {
                format!("reason=reported raw={raw_excerpt}")
            } else {
                format!(
                    "reason=reported:false({}) raw={raw_excerpt}",
                    false_keys.join(",")
                )
            }
        },
    }
}

/// Whether the device-ai plugin is expected to provide native ASR/OCR on
/// this platform. Expected platforms are the ones with a registered plugin
/// backend (macOS/iOS/Android, see the [`device_ai`] routing contract);
/// there a native-path failure is a *degradation* — on Windows/Linux the
/// plugin is absent by design and on web there is no Tauri shell, so their
/// fallback routing is the normal path, not a degradation.
pub fn expects_native_ai(platform: &str) -> bool {
    matches!(platform, "android" | "ios" | "macos")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_ai_expected_only_on_plugin_platforms() {
        for expected in ["android", "ios", "macos"] {
            assert!(expects_native_ai(expected), "{expected} must expect native");
        }
        for other in ["windows", "linux", "web", "unknown"] {
            assert!(!expects_native_ai(other), "{other} must not expect native");
        }
    }
}
