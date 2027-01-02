//! Загрузка контента ступеней (uwuwu#3164): `dictionary/word_steps.json` и
//! индексы кандзи, грамматики по полю `step`. Выполняется после загрузки
//! словарей; установленный контент живёт до конца процесса.

use origa::dictionary::grammar::GRAMMAR_RULES;
use origa::dictionary::kanji::KANJI_DICTIONARY;
use origa::dictionary::vocabulary::word_steps::{
    WordStepTable, init_word_steps, is_word_steps_loaded,
};
use origa::domain::{OrigaError, StepContent, set_step_content};
use origa::traits::CdnProvider;

use crate::repository::cdn_provider;
use crate::utils::now_ms;

const WORD_STEPS_PATH: &str = "dictionary/word_steps.json";

/// Собирает контент из установленных словарей.
pub fn build_step_content(words: &WordStepTable) -> StepContent {
    StepContent::from_dictionaries(
        words,
        KANJI_DICTIONARY.get(),
        GRAMMAR_RULES.get().into_iter().flatten(),
    )
}

pub async fn load_step_content() -> Result<(), OrigaError> {
    if origa::domain::loaded_step_content().is_some() {
        tracing::debug!("Step content already loaded");
        return Ok(());
    }
    if !is_word_steps_loaded() {
        let start = now_ms();
        tracing::info!("Loading word steps...");
        let json = cdn_provider().fetch_text(WORD_STEPS_PATH).await?;
        init_word_steps(&json)?;
        tracing::info!("Word steps loaded ({:.2}s)", (now_ms() - start) / 1000.0);
    }
    let content = build_step_content(word_steps());
    tracing::info!(
        "Step content ready ({} word identities, {} kanji, {} grammar)",
        content.total_identities(origa::domain::StepCategory::Words),
        content.total_identities(origa::domain::StepCategory::Kanji),
        content.total_identities(origa::domain::StepCategory::Grammar),
    );
    set_step_content(content);
    Ok(())
}

fn word_steps() -> &'static WordStepTable {
    origa::dictionary::vocabulary::word_steps::word_steps()
}
