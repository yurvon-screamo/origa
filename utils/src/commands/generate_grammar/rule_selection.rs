//! Which rules to process: by id, by level filter over all rules, with
//! the id/level/title projections of a raw grammar rule value.

use origa::domain::OrigaError;
use serde_json::Value;

pub(super) struct RuleInfo {
    pub index: usize,
    pub rule_id: String,
    pub level: String,
    pub title: String,
}

pub(super) fn collect_rules(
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

fn extract_rule_id(rule: &Value) -> String {
    rule.get("rule_id")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string()
}

fn extract_level(rule: &Value) -> String {
    rule.get("level")
        .and_then(|v| v.as_str())
        .unwrap_or("N5")
        .to_string()
}

fn extract_title(rule: &Value) -> String {
    rule.get("content")
        .and_then(|c| c.get("Russian"))
        .and_then(|r| r.get("title"))
        .and_then(|v| v.as_str())
        .or_else(|| {
            rule.get("content")
                .and_then(|c| c.get("English"))
                .and_then(|e| e.get("title"))
                .and_then(|v| v.as_str())
        })
        .unwrap_or("unknown")
        .to_string()
}
