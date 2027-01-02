//! Set import and listing: pull a card set's words from a URL,
//! save a school lesson's words, list the user's sets.

use super::super::tools::{ToolError, ToolResult, map_learning, ok};
use crate::learning::LearningStore;
use origa::domain::{Card, JapaneseLevel, NativeLanguage};
use serde_json::{Value, json};

use crate::dictionary;

use super::material::{MaterialItem, add_items, material_items};
use super::{invalid, not_found};

/// The words of a well-known set: from the startup index, else from the CDN
/// file verified the same way as at startup (manifest hash + pin when pinned).
async fn set_words(app: &crate::http::AppState, set_id: &str) -> Result<Vec<String>, ToolError> {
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

pub async fn import_set(
    app: &crate::http::AppState,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let set_id = arguments
        .get("set_id")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("set_id is required"))?
        .to_string();
    let words = set_words(app, &set_id).await?;
    let total = words.len();
    let set_for_update = set_id.clone();
    let (created, skipped) = app
        .learning
        .update(subject, move |user| {
            let lang = *user.native_language();
            let items: Vec<MaterialItem> = words
                .iter()
                .map(|word| MaterialItem {
                    kind: "vocabulary".to_string(),
                    surface: word.clone(),
                    grammar_rule_id: String::new(),
                })
                .collect();
            let (created, skipped) = add_items(user, &items, &lang);
            // The set counts as imported only when it put something in.
            if !created.is_empty() {
                user.mark_set_as_imported(set_for_update.clone());
            }
            Ok::<_, origa::domain::OrigaError>((created, skipped))
        })
        .await
        .map_err(map_learning)?;
    let snapshot = app.learning.read(subject).await.map_err(map_learning)?;
    Ok(ok(
        json!({ "total": total, "created": created, "skipped": skipped }),
        &snapshot.snapshot_at,
    ))
}

pub async fn save_school_lesson(
    app: &crate::http::AppState,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let set_id = arguments
        .get("set_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let wanted = material_items(
        &json!({ "items": arguments.get("words").cloned().unwrap_or(json!([])) }),
        "items",
    )?
    .into_iter()
    .map(|item| item.surface)
    .collect::<Vec<String>>();
    let in_set = set_words(app, &set_id).await?;
    let words: Vec<String> = wanted
        .iter()
        .filter(|w| in_set.contains(w))
        .cloned()
        .collect();
    let missing: Vec<String> = wanted
        .iter()
        .filter(|w| !words.contains(w))
        .cloned()
        .collect();
    let set_for_update = set_id.clone();
    let (created, skipped) = app
        .learning
        .update(subject, move |user| {
            let lang = *user.native_language();
            let items: Vec<MaterialItem> = words
                .iter()
                .map(|word| MaterialItem {
                    kind: "vocabulary".to_string(),
                    surface: word.clone(),
                    grammar_rule_id: String::new(),
                })
                .collect();
            let (created, skipped) = add_items(user, &items, &lang);
            if !created.is_empty() {
                user.mark_set_as_imported(set_for_update.clone());
            }
            Ok::<_, origa::domain::OrigaError>((created, skipped))
        })
        .await
        .map_err(map_learning)?;
    let snapshot = app.learning.read(subject).await.map_err(map_learning)?;
    Ok(ok(
        json!({ "created": created, "skipped": skipped, "missing_in_set": missing }),
        &snapshot.snapshot_at,
    ))
}

fn parse_set_words(bytes: &[u8]) -> Result<Vec<String>, ToolError> {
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

pub async fn list_sets(
    app: &crate::http::AppState,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let snapshot = app.learning.read(subject).await.map_err(map_learning)?;
    let imported = snapshot.user.imported_sets();
    let lang = *snapshot.user.native_language();
    let sets: Vec<Value> = dictionary::loaded_sets()
        .into_iter()
        .map(|(set_id, size)| {
            json!({
                "set_id": set_id,
                "title": set_title(&set_id, &lang),
                "kind": "jlpt",
                "size": size,
                "imported": imported.contains(&set_id),
            })
        })
        .collect();
    let (limit, offset) = super::super::tools::page(arguments);
    let total = sets.len();
    let next = super::super::tools::next_cursor(offset + limit, total);
    let sets: Vec<Value> = sets.into_iter().skip(offset).take(limit).collect();
    Ok(ok(
        json!({
            "sets": sets,
            "total": total,
            // The loaded catalogue size and how many sets the user has
            // imported (not only loaded ones) read side by side, so the
            // two numbers stop looking contradictory (task #3582 slice 4).
            "loaded_total": total,
            "imported_count": imported.len(),
            "next_cursor": next,
        }),
        &snapshot.snapshot_at,
    ))
}

fn set_title(set_id: &str, lang: &NativeLanguage) -> String {
    let level = set_id
        .strip_prefix("jlpt_")
        .map(|rest| rest.to_uppercase())
        .unwrap_or_else(|| set_id.to_uppercase());
    let name = match lang {
        NativeLanguage::Russian => "рекомендуемые слова",
        NativeLanguage::Korean => "추천 단어",
        NativeLanguage::Vietnamese => "từ vựng khuyến nghị",
        _ => "recommended words",
    };
    format!("{level}: {name}")
}

/// How a mock-test item asks its question, by card kind (task #3582
/// slice 8).
pub(super) fn question_type(card: &Card) -> &'static str {
    match card {
        Card::Vocabulary(_) | Card::Phrase(_) | Card::Example(_) => "recall_translation",
        Card::Kanji(_) | Card::Counter(_) => "recall_reading_form",
        Card::Grammar(_) => "recall_rule",
    }
}

/// Grammar rule search over the loaded corpus (task #3582 slice 9): a
/// case-insensitive substring over the rule pattern and its keywords,
/// an optional JLPT level, paged like the other lists.
pub async fn search_grammar_rules(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let lang = *snapshot.user.native_language();
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let level_filter = match arguments.get("level").and_then(Value::as_str) {
        Some(raw) => Some(
            raw.parse::<JapaneseLevel>()
                .map_err(|_| invalid("level must be N5..N1"))?,
        ),
        None => None,
    };
    let matched: Vec<Value> = origa::dictionary::grammar::iter_grammar_rules()
        .filter(|rule| level_filter.is_none_or(|level| *rule.level() == level))
        .filter(|rule| {
            query.is_empty()
                || rule
                    .content(&lang)
                    .pattern()
                    .to_lowercase()
                    .contains(&query)
                || rule
                    .keywords()
                    .iter()
                    .flatten()
                    .any(|k| k.to_lowercase().contains(&query))
        })
        .map(|rule| {
            let content = rule.content(&lang);
            json!({
                "rule_id": rule.rule_id().to_string(),
                "pattern": content.pattern(),
                "level": format!("{:?}", rule.level()),
                "short_description": content.short_description(),
            })
        })
        .collect();
    let (limit, offset) = super::super::tools::page(arguments);
    let total = matched.len();
    let next = super::super::tools::next_cursor(offset + limit, total);
    let items: Vec<Value> = matched.into_iter().skip(offset).take(limit).collect();
    Ok(ok(
        json!({ "items": items, "total": total, "next_cursor": next }),
        &snapshot.snapshot_at,
    ))
}
