//! Situation-set tool: the words still missing for a situation.

use super::super::tools::{ToolResult, card_json, map_learning, ok};
use crate::learning::LearningStore;
use serde_json::{Value, json};

pub async fn situation_set(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let situation = arguments
        .get("situation")
        .and_then(Value::as_str)
        .unwrap_or("custom");
    let keywords: Vec<&str> = match situation {
        "interview" => vec!["面接", "履歴書", "志望"],
        "doctor" => vec!["医者", "病院", "薬", "痛い"],
        "city_office" => vec!["市役所", "区役所", "届出", "住所"],
        "travel" => vec!["旅行", "ホテル", "空港", "切符"],
        _ => Vec::new(),
    };
    let custom = arguments
        .get("custom_text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let lang = *snapshot.user.native_language();
    let items: Vec<Value> = snapshot
        .user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| {
            let key = card.card().content_key();
            keywords.iter().any(|kw| key.contains(kw))
                || (!custom.is_empty() && custom.contains(&key))
        })
        .map(|card| card_json(card, &lang))
        .collect();
    Ok(ok(
        json!({ "situation": situation, "items": items }),
        &snapshot.snapshot_at,
    ))
}
