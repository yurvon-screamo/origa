//! Part of `generate_grammar.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn collect_rules(
    grammar: &[Value],
    rule_id: Option<&str>,
    all: bool,
    level: Option<&str>,
) -> Result<Vec<RuleInfo>, OrigaError> {
    let mut rules = Vec::new();

    if let Some(target_id) = rule_id {
        let found = grammar
            .iter()
            .enumerate()
            .find(|(_, rule)| {
                rule.get("rule_id")
                    .and_then(|v| v.as_str())
                    .is_some_and(|id| id == target_id)
            })
            .ok_or_else(|| OrigaError::TokenizerError {
                reason: format!("Rule with id '{}' not found", target_id),
            })?;

        let (index, rule) = found;
        rules.push(RuleInfo {
            index,
            rule_id: target_id.to_string(),
            level: extract_level(rule),
            title: extract_title(rule),
        });
        return Ok(rules);
    }

    if all {
        for (index, rule) in grammar.iter().enumerate() {
            let rule_level = extract_level(rule);
            if let Some(filter_level) = level {
                if rule_level != filter_level {
                    continue;
                }
            }
            rules.push(RuleInfo {
                index,
                rule_id: extract_rule_id(rule),
                level: rule_level,
                title: extract_title(rule),
            });
        }
    }

    Ok(rules)
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_rule_content(
    rule: &mut Value,
    language: &str,
    title: &str,
    short_desc: &str,
    explanation: &str,
    how_to_form: &str,
    examples: &str,
    nuances: &str,
    pro_tip: &str,
    related_patterns: Option<&str>,
) {
    let content = rule.get_mut("content").and_then(|c| c.get_mut(language));

    if let Some(lang_obj) = content {
        // Title convention (#501): the corpus title is curated by hand
        // (pattern + localized qualifier) and must survive LLM enrichment.
        // Only a hollow rule (empty title) takes the generated one.
        let existing_title = lang_obj.get("title").and_then(|v| v.as_str()).unwrap_or("");
        if existing_title.trim().is_empty() {
            lang_obj["title"] = Value::String(title.to_string());
        }
        lang_obj["short_description"] = Value::String(short_desc.to_string());
        lang_obj["explanation"] = Value::String(explanation.to_string());
        lang_obj["how_to_form"] = Value::String(how_to_form.to_string());
        lang_obj["examples"] = Value::String(examples.to_string());
        lang_obj["nuances"] = Value::String(nuances.to_string());
        lang_obj["pro_tip"] = Value::String(pro_tip.to_string());
        if let Some(rp) = related_patterns {
            lang_obj["related_patterns"] = Value::String(rp.to_string());
        } else {
            lang_obj
                .as_object_mut()
                .map(|obj| obj.remove("related_patterns"));
        }
    }
}
