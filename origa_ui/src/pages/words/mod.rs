mod add_word_modal;
mod add_words_preview_modal;
mod add_words_preview_modal_handlers;
mod add_words_preview_modal_state;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod add_words_storage_wasm_tests;
pub(crate) mod analyzed_word_item;
mod anki_import_stage;
mod asr_provider;
mod audio_chunks;
mod audio_input_stage;
mod audio_transcribe;
mod content;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod disposed_read_wasm_tests;
mod header;
mod image_input_stage;
mod inbox;
mod native_file_button;
mod ocr_device_ai;
mod ocr_file_utils;
mod ocr_processing;
// Record panel of the audio tab and its browser-only capture and
// transcription halves.
#[cfg(target_arch = "wasm32")]
mod record_capture;
#[cfg(target_arch = "wasm32")]
mod record_panel;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod record_panel_wasm_tests;
mod record_session;
#[cfg(target_arch = "wasm32")]
mod record_transcribe;
mod transcript;
mod transcript_view;
pub(crate) mod vocabulary_card_item;
mod word_detail;
#[cfg(all(target_arch = "wasm32", test))]
mod word_detail_wasm_tests;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod words_wasm_tests;

pub use content::WordsContent;
pub use header::WordsHeader;
pub use word_detail::WordDetail;

use crate::ui_components::{CardLayout, CardLayoutSize, PageLayout, PageLayoutVariant};
use leptos::prelude::*;

#[component]
pub fn Words() -> impl IntoView {
    let refresh_trigger = RwSignal::new(0u32);
    let add_modal_open = RwSignal::new(false);

    view! {
        <PageLayout variant=PageLayoutVariant::Full test_id="words-page">
            <CardLayout size=CardLayoutSize::Adaptive test_id="words-card">
                <WordsHeader refresh_trigger=refresh_trigger add_modal_open=add_modal_open />
                <WordsContent refresh_trigger=refresh_trigger add_modal_open=add_modal_open />
            </CardLayout>
        </PageLayout>
    }
}
