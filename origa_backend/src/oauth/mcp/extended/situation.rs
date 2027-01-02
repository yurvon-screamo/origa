//! Situation-set tool: the words still missing for a situation.

use super::super::tools::{ToolResult, card_json, map_learning, ok};
use crate::dictionary;
use crate::learning::LearningStore;
use origa::domain::{StudyCard, tokenize_text};

#[cfg(test)]
use super::analytics::{days_for_minutes, minutes_for_load};
use serde_json::{Value, json};

pub async fn situation_set(
    store: &LearningStore,
    source: &dictionary::Source,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let situation = arguments
        .get("situation")
        .and_then(Value::as_str)
        .unwrap_or("custom");
    let keywords: Vec<&str> = match situation {
        "interview" => vec!["面接", "履歴書", "志望"],
        "doctor" => vec!["医者", "病院", "薬", "痛い", "診察", "症状", "治療"],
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
    // Exact-word matching (task #3582 slice 7): a card matches when its
    // surface equals a situation keyword, or when the surface is a word
    // form tokenized from the custom text. Substring hits are gone; an
    // empty result is honest and says so in `note`.
    let custom_words: std::collections::HashSet<String> = if custom.is_empty() {
        Default::default()
    } else {
        tokenize_text(&custom)
            .map(|tokens| {
                tokens
                    .iter()
                    .map(|t| t.orthographic_base_form().to_string())
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut matched: Vec<(&StudyCard, Vec<String>)> = Vec::new();
    for card in snapshot.user.knowledge_set().study_cards().values() {
        let surface = card.card().content_key();
        let mut hits: Vec<String> = keywords
            .iter()
            .filter(|kw| **kw == surface)
            .map(|kw| kw.to_string())
            .collect();
        if hits.is_empty() && custom_words.contains(&surface) {
            hits.push(surface.clone());
        }
        if !hits.is_empty() {
            matched.push((card, hits));
        }
    }
    let refs: Vec<&StudyCard> = matched.iter().map(|(card, _)| *card).collect();
    dictionary::ensure_chunks(source, &refs).await;
    let items: Vec<Value> = matched
        .into_iter()
        .map(|(card, hits)| {
            let mut value = card_json(card, &lang);
            value["matched_keywords"] = json!(hits);
            value
        })
        .collect();
    let mut data = json!({
        "situation": situation,
        "match_basis": "exact_word",
        "items": items,
    });
    if data["items"]
        .as_array()
        .is_some_and(|items| items.is_empty())
    {
        data["note"] = json!(
            "no cards match this situation by exact word; the set is empty rather than filled with unrelated words"
        );
    }
    Ok(ok(data, &snapshot.snapshot_at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::DailyLoad;

    #[test]
    fn minutes_for_load_pins_the_upper_band_bounds() {
        assert_eq!(minutes_for_load(DailyLoad::Minimal), 10);
        assert_eq!(minutes_for_load(DailyLoad::Light), 20);
        assert_eq!(minutes_for_load(DailyLoad::Medium), 35);
        assert_eq!(minutes_for_load(DailyLoad::Hard), 50);
        assert_eq!(minutes_for_load(DailyLoad::Heavy), 70);
        assert_eq!(minutes_for_load(DailyLoad::Maximum), 90);
    }

    #[test]
    fn days_for_minutes_matches_the_load_plan_arithmetic() {
        // 1487 words at 20 minutes a day: 10 new cards a day, 149 days.
        assert_eq!(days_for_minutes(1487, 20), (10, 149));
        assert_eq!(days_for_minutes(0, 20), (10, 0));
        assert_eq!(days_for_minutes(5, 1), (1, 5));
    }
}
