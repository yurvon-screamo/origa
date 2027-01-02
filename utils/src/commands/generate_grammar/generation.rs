//! One rule's generation with retries: up to three attempts, warning
//! per failed attempt, one loud line at the end either way.

use origa::domain::OrigaError;

use crate::api::BilingualGrammarContent;
use crate::api::{ReasoningConfig, generate_grammar_description};

/// One rule's generation inputs: its catalogue position and identity
/// plus the shared API settings.
pub(super) struct GenerationRequest<'a> {
    pub task_index: usize,
    pub total: usize,
    pub title: &'a str,
    pub level: &'a str,
    pub api_base: &'a str,
    pub api_key: &'a str,
    pub model: &'a str,
    pub reasoning: Option<ReasoningConfig>,
}

pub(super) async fn generate_with_retries(
    request: GenerationRequest<'_>,
) -> Result<BilingualGrammarContent, OrigaError> {
    let GenerationRequest {
        task_index,
        total,
        title,
        level,
        api_base,
        api_key,
        model,
        reasoning,
    } = request;
    const MAX_RETRIES: u32 = 3;
    let mut result = Err(OrigaError::TokenizerError {
        reason: "not attempted".to_string(),
    });

    for attempt in 0..MAX_RETRIES {
        let res = generate_grammar_description(
            api_base,
            api_key,
            model,
            title,
            level,
            None,
            reasoning.clone(),
        )
        .await;

        match res {
            Ok(_) => {
                result = res;
                break;
            },
            Err(e) => {
                if attempt + 1 < MAX_RETRIES {
                    tracing::warn!(
                        "[{}/{}] {} ({}) failed (attempt {}/{}): {}, retrying...",
                        task_index + 1,
                        total,
                        title,
                        level,
                        attempt + 1,
                        MAX_RETRIES,
                        e,
                    );
                }
            },
        }
    }

    if result.is_err() {
        tracing::error!(
            "[{}/{}] {} ({}) failed after {} attempts",
            task_index + 1,
            total,
            title,
            level,
            MAX_RETRIES,
        );
    } else {
        tracing::info!(
            "[{}/{}] Generated: {} ({})",
            task_index + 1,
            total,
            title,
            level
        );
    }

    result
}
