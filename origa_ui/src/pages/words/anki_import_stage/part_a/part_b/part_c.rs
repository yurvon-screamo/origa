//! Async processing of a dropped Anki file, extracted without behavior change (uwuwu#3493).

use super::*;

use tracing::error;

/// Reads the dropped file, extracts the deck database and detects fields,
/// driving the stage/error signals exactly as the inline closure did.
pub(super) async fn process_dropped_anki_file(
    file: web_sys::File,
    stage: RwSignal<Stage>,
    error_message: RwSignal<String>,
    detected_fields: RwSignal<Vec<AnkiFieldInfo>>,
    file_bytes: StoredValue<Vec<u8>>,
    disposed: StoredValue<()>,
    i18n: leptos_i18n::I18nContext<crate::i18n::Locale>,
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
