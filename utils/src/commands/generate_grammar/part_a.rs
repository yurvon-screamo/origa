//! Part of `generate_grammar.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

#[allow(clippy::too_many_arguments)]
pub async fn run_generate_grammar(
    rule_id: Option<String>,
    all: bool,
    indices: Option<String>,
    level: Option<String>,
    api_base: String,
    api_key: String,
    workers: usize,
    dry_run: bool,
    grammar_path: Option<PathBuf>,
    model: Option<String>,
    reasoning: bool,
) -> Result<(), OrigaError> {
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

                const MAX_RETRIES: u32 = 3;
                let mut result = Err(OrigaError::TokenizerError {
                    reason: "not attempted".to_string(),
                });

                for attempt in 0..MAX_RETRIES {
                    let res = generate_grammar_description(
                        &api_base,
                        &api_key,
                        &model,
                        &rule_info.title,
                        &rule_info.level,
                        None,
                        reasoning_config.clone(),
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
                                    rule_info.title,
                                    rule_info.level,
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
                        rule_info.title,
                        rule_info.level,
                        MAX_RETRIES,
                    );
                } else {
                    tracing::info!(
                        "[{}/{}] Generated: {} ({})",
                        task_index + 1,
                        total,
                        rule_info.title,
                        rule_info.level
                    );
                }

                (task_index, rule_info.index, result)
            }
        })
        .collect();

    let mut results: Vec<(usize, usize, Result<GeneratedContent, OrigaError>)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    while let Some((task_index, rule_index, result)) = tasks.next().await {
        match result {
            Ok(bilingual) => {
                results.push((
                    task_index,
                    rule_index,
                    Ok(GeneratedContent {
                        ru_title: bilingual.ru.title,
                        ru_short_description: bilingual.ru.short_description,
                        ru_explanation: bilingual.ru.explanation,
                        ru_how_to_form: bilingual.ru.how_to_form,
                        ru_examples: bilingual.ru.examples,
                        ru_nuances: bilingual.ru.nuances,
                        ru_pro_tip: bilingual.ru.pro_tip,
                        ru_related_patterns: bilingual.ru.related_patterns,
                        en_title: bilingual.en.title,
                        en_short_description: bilingual.en.short_description,
                        en_explanation: bilingual.en.explanation,
                        en_how_to_form: bilingual.en.how_to_form,
                        en_examples: bilingual.en.examples,
                        en_nuances: bilingual.en.nuances,
                        en_pro_tip: bilingual.en.pro_tip,
                        en_related_patterns: bilingual.en.related_patterns,
                    }),
                ));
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
            update_rule_content(
                rule,
                "Russian",
                &content.ru_title,
                &content.ru_short_description,
                &content.ru_explanation,
                &content.ru_how_to_form,
                &content.ru_examples,
                &content.ru_nuances,
                &content.ru_pro_tip,
                content.ru_related_patterns.as_deref(),
            );
            update_rule_content(
                rule,
                "English",
                &content.en_title,
                &content.en_short_description,
                &content.en_explanation,
                &content.en_how_to_form,
                &content.en_examples,
                &content.en_nuances,
                &content.en_pro_tip,
                content.en_related_patterns.as_deref(),
            );
        }
    }

    save_grammar_json(&path, &grammar_data)?;

    tracing::info!("Done. Processed {} rule(s)", total);
    Ok(())
}
