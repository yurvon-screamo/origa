//! Part of `extended.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn coverage(user: &User, text: &str) -> ToolResult {
    let scored = score_content(text, user.knowledge_set().study_cards())
        .map_err(|e| invalid(format!("text does not tokenize: {e}")))?;
    let known = scored.known_words().len() + scored.known_kanji().len();
    let unknown = scored.unknown_words().len() + scored.unknown_kanji().len();
    let pct = if known + unknown == 0 {
        100.0
    } else {
        known as f64 * 100.0 / (known + unknown) as f64
    };
    let tokens_total = tokenize_text(text).map(|tokens| tokens.len()).unwrap_or(0);
    Ok(json!({
        "coverage_pct": (pct * 10.0).round() / 10.0,
        "known_words": scored.known_words(),
        "unknown_words": scored.unknown_words(),
        "known_kanji": scored.known_kanji(),
        "unknown_kanji": scored.unknown_kanji(),
        "tokens_total": tokens_total,
    }))
}
pub async fn check_writing(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let text = text_argument(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let data = coverage(&snapshot.user, &text)?;
    let empty: Vec<Value> = Vec::new();
    let corrections: Vec<Value> = data["unknown_words"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(|word| {
            json!({
                "word": word,
                "issue": "unknown_word",
                "card_proposal": { "kind": "vocabulary", "surface": word },
            })
        })
        .collect();
    Ok(ok(
        json!({
            "corrections": corrections,
            "coverage_pct": data["coverage_pct"],
            "level_note": "Unknown words are proposed as cards; commit them with commit_cards.",
        }),
        &snapshot.snapshot_at,
    ))
}
/// The words of a well-known set: from the startup index, else from the CDN
/// file verified the same way as at startup (manifest hash + pin when pinned).
pub(crate) async fn set_words(
    app: &crate::http::AppState,
    set_id: &str,
) -> Result<Vec<String>, ToolError> {
    if let Some(words) = dictionary::set_words(set_id) {
        return Ok(words);
    }
    if set_id.contains("..") {
        return Err(not_found("set not found"));
    }
    let path = origa::domain::resolve_set_path(set_id);
    let bytes = dictionary::fetch_verified(&app.dictionary_source, &path)
        .await
        .map_err(|e| not_found(format!("set not found: {e}")))?;
    parse_set_words(&bytes)
}
pub(crate) fn parse_set_words(bytes: &[u8]) -> Result<Vec<String>, ToolError> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|e| not_found(format!("set does not parse: {e}")))?;
    Ok(value
        .get("words")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.as_str()
                        .map(str::to_string)
                        .or_else(|| item.get("word").and_then(Value::as_str).map(str::to_string))
                })
                .collect::<Vec<String>>()
        })
        .unwrap_or_default())
}
pub(crate) fn level_coverage(user: &User, level: JapaneseLevel) -> (usize, usize, Vec<String>) {
    let Some(content) = loaded_jlpt_content() else {
        return (0, 0, Vec::new());
    };
    let words = content
        .words_by_level
        .get(&level)
        .cloned()
        .unwrap_or_default();
    let total = words.len();
    let mut known = 0;
    let mut gaps = Vec::new();
    for word in &words {
        let is_known = user
            .knowledge_set()
            .vocabulary_card_by_word(word)
            .is_some_and(|(_, card)| card.memory().is_known_card());
        if is_known {
            known += 1;
        } else if gaps.len() < 20 {
            gaps.push(word.clone());
        }
    }
    (known, total, gaps)
}
