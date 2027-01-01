use crate::api::{ReasoningConfig, generate_grammar_description};
use futures::stream::{FuturesUnordered, StreamExt};
use origa::domain::OrigaError;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Semaphore;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;



fn save_grammar_json(path: &PathBuf, data: &Value) -> Result<(), OrigaError> {
    let json = serde_json::to_string_pretty(data).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to serialize grammar JSON: {}", e),
    })?;
    fs::write(path, json).map_err(|e| OrigaError::TokenizerError {
        reason: format!("Failed to write {}: {}", path.display(), e),
    })
}

struct RuleInfo {
    index: usize,
    rule_id: String,
    level: String,
    title: String,
}

struct GeneratedContent {
    ru_title: String,
    ru_short_description: String,
    ru_explanation: String,
    ru_how_to_form: String,
    ru_examples: String,
    ru_nuances: String,
    ru_pro_tip: String,
    ru_related_patterns: Option<String>,
    en_title: String,
    en_short_description: String,
    en_explanation: String,
    en_how_to_form: String,
    en_examples: String,
    en_nuances: String,
    en_pro_tip: String,
    en_related_patterns: Option<String>,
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


