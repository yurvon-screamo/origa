//! Extended MCP tools for origa#3165: content checks, material intake,
//! analytics and mock tests. Implementations stay on existing domain
//! functions (`score_content`, dictionary constructors, JLPT content);
//! this module only adapts them to tool arguments.

use super::tools::{ToolError, ToolResult, card_json, card_kind, map_learning, ok};
use crate::dictionary;
use crate::learning::LearningStore;
use origa::domain::{
    Card, CounterCard, GrammarRuleCard, JapaneseLevel, KanjiCard, NativeLanguage, StudyCard, User,
    VocabularyCard, loaded_jlpt_content, score_content, tokenize_text,
};
use serde_json::{Value, json};
use ulid::Ulid;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


const MAX_ITEMS: usize = 50;

fn invalid(message: impl Into<String>) -> ToolError {
    ToolError::new("invalid_argument", message, false)
}

fn not_found(message: impl Into<String>) -> ToolError {
    ToolError::new("not_found", message, false)
}

/// One material item: what the bot asked to add.
struct MaterialItem {
    kind: String,
    surface: String,
    grammar_rule_id: String,
}


fn text_argument(arguments: &Value) -> Result<String, ToolError> {
    let text = arguments
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("text is required"))?;
    if text.chars().count() > 4000 {
        return Err(invalid("text is longer than 4000 characters"));
    }
    Ok(text.to_string())
}

pub async fn check_text_coverage(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let text = text_argument(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let data = coverage(&snapshot.user, &text)?;
    Ok(ok(data, &snapshot.snapshot_at))
}


async fn intake(store: &LearningStore, subject: &str, items: Vec<MaterialItem>) -> ToolResult {
    let (created, skipped) = store
        .update(subject, move |user| {
            let lang = *user.native_language();
            Ok::<_, origa::domain::OrigaError>(add_items(user, &items, &lang))
        })
        .await
        .map_err(map_learning)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    Ok(ok(
        json!({ "created": created, "skipped": skipped }),
        &snapshot.snapshot_at,
    ))
}

pub async fn add_material(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    intake(store, subject, material_items(arguments, "items")?).await
}

pub async fn commit_cards(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    intake(store, subject, material_items(arguments, "cards")?).await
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
    let (limit, offset) = super::tools::page(arguments);
    let total = sets.len();
    let next = super::tools::next_cursor(offset + limit, total);
    let sets: Vec<Value> = sets.into_iter().skip(offset).take(limit).collect();
    Ok(ok(
        json!({ "sets": sets, "total": total, "next_cursor": next }),
        &snapshot.snapshot_at,
    ))
}


fn weak_cards(user: &User) -> Vec<&StudyCard> {
    let mut cards: Vec<&StudyCard> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| card.memory().lapses() >= 2)
        .collect();
    cards.sort_by_key(|card| std::cmp::Reverse(card.memory().lapses()));
    cards
}



fn parse_level(arguments: &Value) -> Result<JapaneseLevel, ToolError> {
    let raw = arguments
        .get("target_jlpt")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("target_jlpt is required (N5..N1)"))?;
    raw.parse::<JapaneseLevel>()
        .map_err(|_| invalid("target_jlpt must be N5..N1"))
}

fn levels_up_to(target: JapaneseLevel) -> Vec<JapaneseLevel> {
    JapaneseLevel::ALL
        .iter()
        .copied()
        .take_while(|level| *level != target)
        .chain(std::iter::once(target))
        .collect()
}

/// The words of a level as the server loaded them.
fn level_coverage_words(level: JapaneseLevel) -> Vec<String> {
    let Some(content) = loaded_jlpt_content() else {
        return Vec::new();
    };
    content
        .words_by_level
        .get(&level)
        .map(|words| words.iter().map(|word| word.to_string()).collect())
        .unwrap_or_default()
}


fn remaining_to(user: &User, target: JapaneseLevel) -> usize {
    levels_up_to(target)
        .iter()
        .map(|level| {
            let (known, total, _) = level_coverage(user, *level);
            total - known
        })
        .sum()
}



async fn db_client(app: &crate::http::AppState) -> Result<deadpool_postgres::Client, ToolError> {
    app.db
        .pool()
        .get()
        .await
        .map_err(|_| ToolError::new("upstream_unavailable", "database is unreachable", true))
}

/// Takes the `submitted` mark off a test whose submit did not complete, so
/// the caller can submit again. A failed release is logged: the test then
/// stays spent and the next submit answers `already_submitted`.
async fn release_test(client: &deadpool_postgres::Client, subject: &str, test_id: &str) {
    if let Err(e) = client
        .execute(
            "UPDATE audit_log SET detail = detail - 'submitted'
             WHERE event = 'mock_test' AND trailbase_id = $1 AND detail ->> 'test_id' = $2",
            &[&subject.to_string(), &test_id.to_string()],
        )
        .await
    {
        tracing::warn!(error = %e, test_id, "mock test stays marked as submitted after a failed submit");
    }
}


