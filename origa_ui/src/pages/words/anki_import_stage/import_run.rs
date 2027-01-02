//! Running the import: tokenizer warm-up, then the use case.
//!
//! The tokenizer failure branch keeps its historical shape (error
//! text shown, stage Done, dialog closed) — the import never ran, so
//! the user sees the failure where the success would have landed.

use leptos::prelude::*;
use origa::use_cases::{AnkiCard, ImportAnkiPackUseCase};
use tracing::error;

use super::Stage;
use crate::repository::HybridUserRepository;

type I18n = leptos_i18n::I18nContext<crate::i18n::Locale>;

/// Signals the import outcome lands on.
pub(super) struct ImportUi {
    pub stage: RwSignal<Stage>,
    pub error_message: RwSignal<String>,
    pub imported_count: RwSignal<usize>,
    pub refresh_trigger: RwSignal<u32>,
    pub is_open: RwSignal<bool>,
}

pub(super) async fn run_import(
    repo: HybridUserRepository,
    cards: Vec<AnkiCard>,
    i18n: I18n,
    disposed: StoredValue<()>,
    ui: ImportUi,
) {
    let ImportUi {
        stage,
        error_message,
        imported_count,
        refresh_trigger,
        is_open,
    } = ui;
    // Anki import tokenizes the extracted questions (#521).
    if let Err(e) = crate::loaders::dictionary::ensure_tokenizer_loaded().await {
        tracing::warn!("tokenizer unavailable for Anki import: {e:?}");
        if !disposed.is_disposed() {
            error_message.set(e.to_string());
            stage.set(Stage::Done);
            is_open.set(false);
        }
        return;
    }

    let use_case = ImportAnkiPackUseCase::new(&repo);
    match use_case.execute(cards).await {
        Ok(result) => {
            if disposed.is_disposed() {
                return;
            }
            imported_count.set(result.total_created_count);
            stage.set(Stage::Done);
            refresh_trigger.update(|v| *v += 1);
            is_open.set(false);
        },
        Err(e) => {
            error!(error = %e, "Anki pack import failed");
            if disposed.is_disposed() {
                return;
            }
            stage.set(Stage::Error);
            error_message.set(
                i18n.get_keys()
                    .words()
                    .anki_import()
                    .import_error()
                    .inner()
                    .to_string()
                    .replacen("{}", &e.to_string(), 1),
            );
        },
    }
}
