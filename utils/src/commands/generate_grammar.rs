//! Generate grammar descriptions for selected rules: select rules,
//! fan out generation with retries (generation submodule), apply the
//! results (rule_update) and save. Rule selection, the corpus store
//! and one rule's generation live in submodules.

mod generation;
mod rule_selection;
mod rule_update;
mod store;

use std::path::PathBuf;
use std::sync::Arc;

use futures::stream::{FuturesUnordered, StreamExt};
use origa::domain::OrigaError;
use tokio::sync::Semaphore;

use crate::api::{BilingualGrammarContent, ReasoningConfig};

use generation::{GenerationRequest, generate_with_retries};
use rule_selection::collect_rules;
use rule_update::update_rule_content;
use store::{load_grammar_json, resolve_grammar_path, save_grammar_json};

/// CLI inputs of the generation run (one struct instead of an
/// eleven-argument list).
pub struct GenerateGrammarOptions {
    pub rule_id: Option<String>,
    pub all: bool,
    pub indices: Option<String>,
    pub level: Option<String>,
    pub api_base: String,
    pub api_key: String,
    pub workers: usize,
    pub dry_run: bool,
    pub grammar_path: Option<PathBuf>,
    pub model: Option<String>,
    pub reasoning: bool,
}

pub async fn run_generate_grammar(options: GenerateGrammarOptions) -> Result<(), OrigaError> {
    let GenerateGrammarOptions {
        rule_id,
        all,
        indices,
        level,
        api_base,
        api_key,
        workers,
        dry_run,
        grammar_path,
        model,
        reasoning,
    } = options;
    let model = model.as_deref().unwrap_or("llm").to_string();
    let reasoning_config = if reasoning {
        Some(ReasoningConfig::high())
    } else {
        None
    };

    // Parse indices if provided
    let target_indices: Option<Vec<usize>> = indices.map(|s| {
        s.split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect()
    });

    if rule_id.is_none() && !all && target_indices.is_none() {
        return Err(OrigaError::TokenizerError {
            reason:
                "Specify --rule-id <ID>, --indices <idx1,idx2,...>, or use --all for batch mode"
                    .to_string(),
        });
    }

    let path = resolve_grammar_path(grammar_path.as_ref());
    tracing::info!("Loading grammar from: {}", path.display());

    let grammar_data = load_grammar_json(&path)?;

    let grammar_array = grammar_data
        .get("grammar")
        .and_then(|g| g.as_array())
        .ok_or_else(|| OrigaError::TokenizerError {
            reason: "grammar.json has invalid structure: missing 'grammar' array".to_string(),
        })?;

    // When indices are provided, collect all rules first (ignore level filter)
    let collect_all = all || target_indices.is_some();
    let mut rules = collect_rules(
        grammar_array,
        rule_id.as_deref(),
        collect_all,
        level.as_deref(),
    )?;

    // Filter by indices if provided
    if let Some(ref indices) = target_indices {
        rules.retain(|rule| indices.contains(&rule.index));
    }

    if rules.is_empty() {
        tracing::info!("No rules to process");
        return Ok(());
    }

    tracing::info!(
        "Found {} rule(s) to process with {} worker(s)",
        rules.len(),
        workers
    );

    if dry_run {
        for (i, rule) in rules.iter().enumerate() {
            tracing::info!(
                "  [{}/{}] {} ({}) - {}",
                i + 1,
                rules.len(),
                rule.title,
                rule.level,
                rule.rule_id
            );
        }
        return Ok(());
    }

    let total = rules.len();
    let semaphore = Arc::new(Semaphore::new(workers.max(1)));
    let api_base = Arc::new(api_base);
    let api_key = Arc::new(api_key);
    let model = Arc::new(model);

    let mut tasks: FuturesUnordered<_> = rules
        .into_iter()
        .enumerate()
        .map(|(task_index, rule_info)| {
            let permit = semaphore.clone().acquire_owned();
            let api_base = api_base.clone();
            let api_key = api_key.clone();
            let model = model.clone();
            let reasoning_config = reasoning_config.clone();

            async move {
                let Ok(_permit) = permit.await else {
                    return (
                        task_index,
                        rule_info.index,
                        Err(OrigaError::LlmError {
                            reason: "semaphore closed".to_string(),
                        }),
                    );
                };

                let result = generate_with_retries(GenerationRequest {
                    task_index,
                    total,
                    title: &rule_info.title,
                    level: &rule_info.level,
                    api_base: &api_base,
                    api_key: &api_key,
                    model: &model,
                    reasoning: reasoning_config.clone(),
                })
                .await;

                (task_index, rule_info.index, result)
            }
        })
        .collect();

    let mut results: Vec<(usize, usize, Result<BilingualGrammarContent, OrigaError>)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    while let Some((task_index, rule_index, result)) = tasks.next().await {
        match result {
            Ok(bilingual) => {
                results.push((task_index, rule_index, Ok(bilingual)));
            },
            Err(e) => {
                let msg = format!("Rule index {}: {}", rule_index, e);
                tracing::error!("{}", msg);
                errors.push(msg);
            },
        }
    }

    if !errors.is_empty() {
        tracing::error!("{} rule(s) failed to generate", errors.len());
        for err in &errors {
            tracing::error!("  - {}", err);
        }
        return Err(OrigaError::TokenizerError {
            reason: format!("{} rule(s) failed to generate", errors.len()),
        });
    }

    // Apply all results to grammar data
    let mut grammar_data = load_grammar_json(&path)?;
    let grammar_array = grammar_data
        .get_mut("grammar")
        .and_then(|g| g.as_array_mut())
        .ok_or_else(|| OrigaError::TokenizerError {
            reason: "grammar.json has invalid structure: missing 'grammar' array".to_string(),
        })?;

    for (_, rule_index, content_result) in results {
        let content = content_result?;
        if let Some(rule) = grammar_array.get_mut(rule_index) {
            update_rule_content(rule, "Russian", &content.ru);
            update_rule_content(rule, "English", &content.en);
        }
    }

    save_grammar_json(&path, &grammar_data)?;

    tracing::info!("Done. Processed {} rule(s)", total);
    Ok(())
}
