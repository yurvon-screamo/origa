//! Loading the picked .apkg: read bytes, extract the deck database,
//! detect its fields. Every failure is a stage error with the
//! localized message; disposed mounts stop before touching signals.

use leptos::prelude::*;
use origa::use_cases::{AnkiFieldInfo, extract_anki_db_bytes, read_anki_database};
use tracing::error;

use super::Stage;
use crate::utils::file::read_file_as_bytes;

type I18n = leptos_i18n::I18nContext<crate::i18n::Locale>;

pub(super) async fn load_deck(
    file: web_sys::File,
    i18n: I18n,
    disposed: StoredValue<()>,
    stage: RwSignal<Stage>,
    error_message: RwSignal<String>,
    file_bytes: StoredValue<Vec<u8>>,
    detected_fields: RwSignal<Vec<AnkiFieldInfo>>,
) {
    let bytes = match read_file_as_bytes(&file).await {
        Ok(b) => b,
        Err(e) => {
            error!(error = %e, "Anki import file read failed");
            if disposed.is_disposed() {
                return;
            }
            stage.set(Stage::Error);
            error_message.set(
                i18n.get_keys()
                    .words()
                    .anki_import()
                    .file_read_error()
                    .inner()
                    .to_string()
                    .replacen("{}", &e.to_string(), 1),
            );
            return;
        },
    };
    if disposed.is_disposed() {
        return;
    }
    file_bytes.set_value(bytes.clone());

    let db_bytes = match extract_anki_db_bytes(&bytes) {
        Ok(b) => b,
        Err(e) => {
            error!(error = %e, "Anki deck bytes extraction failed");
            if disposed.is_disposed() {
                return;
            }
            stage.set(Stage::Error);
            error_message.set(
                i18n.get_keys()
                    .words()
                    .anki_import()
                    .deck_read_error()
                    .inner()
                    .to_string()
                    .replacen("{}", &e.to_string(), 1),
            );
            return;
        },
    };
    match read_anki_database(&db_bytes) {
        Ok(deck_info) => {
            if disposed.is_disposed() {
                return;
            }
            if deck_info.detected_fields.is_empty() {
                stage.set(Stage::Error);
                error_message.set(
                    i18n.get_keys()
                        .words()
                        .anki_import()
                        .fields_not_found()
                        .inner()
                        .to_string(),
                );
                return;
            }
            detected_fields.set(deck_info.detected_fields);
            stage.set(Stage::FieldSelect);
        },
        Err(e) => {
            error!(error = %e, "Anki deck database parse failed");
            if disposed.is_disposed() {
                return;
            }
            stage.set(Stage::Error);
            error_message.set(
                i18n.get_keys()
                    .words()
                    .anki_import()
                    .deck_read_error()
                    .inner()
                    .to_string()
                    .replacen("{}", &e.to_string(), 1),
            );
        },
    }
}
