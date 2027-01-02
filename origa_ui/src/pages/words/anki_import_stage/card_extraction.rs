//! Extracting cards for the chosen word/translation fields.

use leptos::prelude::*;
use origa::use_cases::{AnkiCard, extract_cards};
use tracing::error;

use super::Stage;

type I18n = leptos_i18n::I18nContext<crate::i18n::Locale>;

/// Signals the extraction outcome lands on.
pub(super) struct ExtractUi {
    pub stage: RwSignal<Stage>,
    pub error_message: RwSignal<String>,
    pub extracted_cards: RwSignal<Vec<AnkiCard>>,
}

pub(super) async fn extract_selected(
    bytes: Vec<u8>,
    word_field: String,
    trans_opt: Option<String>,
    i18n: I18n,
    disposed: StoredValue<()>,
    ui: ExtractUi,
) {
    let ExtractUi {
        stage,
        error_message,
        extracted_cards,
    } = ui;
    gloo_timers::future::sleep(std::time::Duration::from_millis(50)).await;

    if disposed.is_disposed() {
        return;
    }

    match extract_cards(&bytes, &word_field, trans_opt.as_deref()) {
        Ok((cards, _)) => {
            if cards.is_empty() {
                stage.set(Stage::Error);
                error_message.set(
                    i18n.get_keys()
                        .words()
                        .anki_import()
                        .cards_not_found()
                        .inner()
                        .to_string(),
                );
                return;
            }
            extracted_cards.set(cards);
            stage.set(Stage::Preview);
        },
        Err(e) => {
            error!(error = %e, "Anki card extraction failed");
            stage.set(Stage::Error);
            error_message.set(
                i18n.get_keys()
                    .words()
                    .anki_import()
                    .extraction_error()
                    .inner()
                    .to_string()
                    .replacen("{}", &e.to_string(), 1),
            );
        },
    }
}
