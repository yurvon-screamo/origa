//! MCP tools over the existing domain (task origa#3165, slices 4-6).
//! Every call reads the user's row through the learning store; writes go
//! through the same update path. Scopes: `read` for reads, `review` for
//! rating, `write` for material and goals.

use super::Caller;
use crate::learning::LearningError;
use crate::oauth::SCOPES;
use origa::domain::{DailyLoad, RateMode, Rating, RatingContext, User};
use origa::domain::{StudyCard, StudyTotals};
use serde_json::{Value, json};
use ulid::Ulid;

type ToolResult = Result<Value, (i32, String)>;

fn err(code: &str, message: &str, retry: bool) -> (i32, String) {
    let _ = (code, retry);
    (-32000, message.to_string())
}

fn tool_error(code: &str, message: &str, retry: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true,
        "structuredContent": { "ok": false, "error": { "code": code, "message": message, "retry": retry } }
    })
}

fn ok(data: Value, snapshot_at: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": data.to_string() }],
        "structuredContent": { "ok": true, "data": data, "snapshot_at": snapshot_at }
    })
}

pub fn list() -> Value {
    let tools: Vec<Value> = schemas()
        .iter()
        .map(|(name, scope, description, schema)| {
            json!({
                "name": name,
                "description": description,
                "inputSchema": schema,
                "annotations": {
                    "readOnlyHint": *scope == "read",
                    "destructiveHint": false,
                    "openWorldHint": false,
                }
            })
        })
        .collect();
    json!({ "tools": tools })
}

fn schemas() -> Vec<(&'static str, &'static str, &'static str, Value)> {
    vec![
        (
            "get_profile",
            "read",
            "The user's profile: level, native language, daily load, totals and imported sets.",
            json!({"type":"object","properties":{}}),
        ),
        (
            "get_stats",
            "read",
            "Study totals and the daily review history, newest first.",
            json!({"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":200,"default":50}}}),
        ),
        (
            "get_due_queue",
            "read",
            "Cards due for review now, most overdue first.",
            json!({"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":200,"default":50}}}),
        ),
        (
            "get_user_material",
            "read",
            "The user's own cards, optionally filtered by kind.",
            json!({"type":"object","properties":{"kind":{"type":"string","enum":["vocabulary","kanji","grammar","phrase","counter","example"]},"limit":{"type":"integer","minimum":1,"maximum":200,"default":50},"cursor":{"type":"string"}}}),
        ),
        (
            "rate_card",
            "review",
            "Rate one card again or good in FSRS (the app's two-button rating).",
            json!({"type":"object","properties":{"id":{"type":"string"},"rating":{"type":"string","enum":["again","good"]}},"required":["id","rating"]}),
        ),
        (
            "set_goal",
            "write",
            "Set the daily load: minimal, light, medium, hard, heavy or maximum.",
            json!({"type":"object","properties":{"daily_load":{"type":"string","enum":["minimal","light","medium","hard","heavy","maximum"]}},"required":["daily_load"]}),
        ),
        (
            "get_insights",
            "read",
            "Accuracy by card kind and the weak cards with repeated lapses.",
            json!({"type":"object","properties":{}}),
        ),
        (
            "get_error_breakdown",
            "read",
            "Cards grouped by kind or by reason (leech, young, mature).",
            json!({"type":"object","properties":{"group_by":{"type":"string","enum":["card_kind","reason"],"default":"card_kind"}}}),
        ),
        (
            "get_readiness_forecast",
            "read",
            "JLPT coverage up to a target level, recent pace and a projected ready date.",
            json!({"type":"object","properties":{"target_jlpt":{"type":"string","enum":["N5","N4","N3","N2","N1"]}},"required":["target_jlpt"]}),
        ),
        (
            "check_text_coverage",
            "read",
            "How much of a text the user's vocabulary and kanji already cover.",
            json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}),
        ),
        (
            "mine_text",
            "read",
            "Unknown words of a text proposed as new cards; writes nothing.",
            json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}),
        ),
        (
            "check_writing",
            "read",
            "Unknown words in the user's writing proposed as cards.",
            json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}),
        ),
        (
            "get_situation_set",
            "read",
            "The user's own cards for a situation: interview, doctor, city_office, travel or custom text.",
            json!({"type":"object","properties":{"situation":{"type":"string"},"custom_text":{"type":"string"}}}),
        ),
        (
            "get_load_plan",
            "read",
            "Daily new-card load that fits the minutes per day and reaches the target level.",
            json!({"type":"object","properties":{"minutes_per_day":{"type":"integer","minimum":1},"target_jlpt":{"type":"string","enum":["N5","N4","N3","N2","N1"]}},"required":["minutes_per_day","target_jlpt"]}),
        ),
        (
            "create_mock_test",
            "read",
            "A mock test from weak cards and the uncovered part of a JLPT level.",
            json!({"type":"object","properties":{"target_jlpt":{"type":"string","enum":["N5","N4","N3","N2","N1"]},"size":{"type":"integer","minimum":1,"maximum":40}},"required":["target_jlpt"]}),
        ),
        (
            "submit_mock_test",
            "write",
            "Submit mock-test answers for card ids; correct rates good, wrong rates again.",
            json!({"type":"object","properties":{"answers":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"correct":{"type":"boolean"}},"required":["id","correct"]}}},"required":["answers"]}),
        ),
        (
            "add_material",
            "write",
            "Add dictionary words as new vocabulary cards (at most 50).",
            json!({"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":{"word":{"type":"string"}},"required":["word"]}}},"required":["items"]}),
        ),
        (
            "commit_cards",
            "write",
            "Commit proposed cards from mining or writing checks (words, at most 50).",
            json!({"type":"object","properties":{"cards":{"type":"array","items":{"type":"object","properties":{"word":{"type":"string"}},"required":["word"]}}},"required":["cards"]}),
        ),
        (
            "import_set",
            "write",
            "Import a whole well-known set (for example a JLPT level or a textbook) without duplicates.",
            json!({"type":"object","properties":{"set_id":{"type":"string"}},"required":["set_id"]}),
        ),
        (
            "save_school_lesson",
            "write",
            "Add the words of one school lesson from a set, skipping duplicates.",
            json!({"type":"object","properties":{"set_id":{"type":"string"},"words":{"type":"array","items":{"type":"string"}},"lesson_title":{"type":"string"}},"required":["set_id","words"]}),
        ),
        (
            "list_sets",
            "read",
            "Well-known sets loaded on the server, with sizes and import flags.",
            json!({"type":"object","properties":{}}),
        ),
    ]
}

pub async fn call(app: &crate::http::AppState, caller: &Caller, params: &Value) -> ToolResult {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "tools/call needs a name".to_string()))?;
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let schemas = schemas();
    let Some((_, scope, _, _)) = schemas.iter().find(|(tool, ..)| *tool == name) else {
        return Err((-32602, format!("unknown tool: {name}")));
    };
    if !scope_allowed(app, caller, scope).await {
        return Ok(tool_error(
            "forbidden_scope",
            "the token does not carry this scope",
            false,
        ));
    }
    let result = execute(app, caller, name, &arguments).await;
    audit(app, caller, name, result.is_ok()).await;
    match result {
        Ok(value) => Ok(value),
        Err(admin) => Err(admin),
    }
}

async fn scope_allowed(app: &crate::http::AppState, caller: &Caller, scope: &str) -> bool {
    let _ = app;
    caller.has_scope(scope) || (scope == "read" && caller.scopes.is_empty())
}

async fn audit(app: &crate::http::AppState, caller: &Caller, tool: &str, ok: bool) {
    let Ok(client) = app.db.pool().get().await else {
        tracing::warn!("audit: no database connection");
        return;
    };
    if let Err(e) = client
        .execute(
            "INSERT INTO audit_log (at, trailbase_id, client_id, event, detail)
             VALUES (now(), $1, $2, $3, $4)",
            &[
                &caller.subject,
                &caller.client_id,
                &tool,
                &json!({ "ok": ok }),
            ],
        )
        .await
    {
        tracing::warn!(error = %e, "audit insert failed");
    }
}

async fn execute(
    app: &crate::http::AppState,
    caller: &Caller,
    name: &str,
    arguments: &Value,
) -> ToolResult {
    let store = &app.learning;
    match name {
        "get_profile" => {
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            Ok(ok(profile(&snapshot.user), &snapshot.snapshot_at))
        },
        "get_stats" => {
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let limit = limit(arguments, 50);
            Ok(ok(stats(&snapshot.user, limit), &snapshot.snapshot_at))
        },
        "get_due_queue" => {
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let limit = limit(arguments, 50);
            let cards: Vec<Value> = due_cards(&snapshot.user, limit)
                .into_iter()
                .map(card_json)
                .collect();
            Ok(ok(json!({ "cards": cards }), &snapshot.snapshot_at))
        },
        "get_user_material" => {
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let kind = arguments.get("kind").and_then(Value::as_str);
            let limit = limit(arguments, 50);
            let mut cards: Vec<Value> = all_cards(&snapshot.user)
                .filter(|card| kind.is_none() || kind == Some(card_kind(card.card())))
                .map(card_json)
                .collect();
            cards.truncate(limit);
            Ok(ok(json!({ "cards": cards }), &snapshot.snapshot_at))
        },
        "rate_card" => {
            let id = arguments
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| err("invalid_argument", "id is required", false))?;
            let card_id: Ulid = id
                .parse()
                .map_err(|_| err("invalid_argument", "id is not a card ULID", false))?;
            let rating = match arguments.get("rating").and_then(Value::as_str) {
                Some("again") => Rating::Again,
                Some("good") => Rating::Good,
                _ => {
                    return Err(err(
                        "invalid_argument",
                        "rating must be again or good",
                        false,
                    ));
                },
            };
            store
                .update(&caller.subject, move |user| {
                    user.rate_card(
                        card_id,
                        rating,
                        RateMode::StandardLesson,
                        RatingContext::Explicit,
                    )
                })
                .await
                .map_err(map_learning)?;
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let card = snapshot
                .user
                .knowledge_set()
                .get_card(card_id)
                .map(card_json)
                .unwrap_or_else(|| json!({ "id": id }));
            Ok(ok(card, &snapshot.snapshot_at))
        },
        "set_goal" => {
            let load = match arguments.get("daily_load").and_then(Value::as_str) {
                Some("minimal") => DailyLoad::Minimal,
                Some("light") => DailyLoad::Light,
                Some("medium") => DailyLoad::Medium,
                Some("hard") => DailyLoad::Hard,
                Some("heavy") => DailyLoad::Heavy,
                Some("maximum") => DailyLoad::Maximum,
                _ => return Err(err("invalid_argument", "unknown daily_load", false)),
            };
            store
                .update(&caller.subject, move |user| {
                    user.set_daily_load(load);
                    Ok(())
                })
                .await
                .map_err(map_learning)?;
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            Ok(ok(profile(&snapshot.user), &snapshot.snapshot_at))
        },
        "check_text_coverage" => {
            super::extended::check_text_coverage(store, &caller.subject, arguments).await
        },
        "mine_text" => super::extended::mine_text(store, &caller.subject, arguments).await,
        "check_writing" => super::extended::check_writing(store, &caller.subject, arguments).await,
        "add_material" => super::extended::add_material(store, &caller.subject, arguments).await,
        "commit_cards" => super::extended::commit_cards(store, &caller.subject, arguments).await,
        "import_set" => super::extended::import_set(app, &caller.subject, arguments).await,
        "save_school_lesson" => {
            super::extended::save_school_lesson(app, &caller.subject, arguments).await
        },
        "list_sets" => super::extended::list_sets(app, &caller.subject).await,
        "get_insights" => super::extended::insights(store, &caller.subject, arguments).await,
        "get_error_breakdown" => {
            super::extended::error_breakdown(store, &caller.subject, arguments).await
        },
        "get_readiness_forecast" => {
            super::extended::readiness_forecast(store, &caller.subject, arguments).await
        },
        "get_load_plan" => super::extended::load_plan(store, &caller.subject, arguments).await,
        "create_mock_test" => {
            super::extended::create_mock_test(store, &caller.subject, arguments).await
        },
        "submit_mock_test" => {
            super::extended::submit_mock_test(store, &caller.subject, arguments).await
        },
        "get_situation_set" => {
            super::extended::situation_set(store, &caller.subject, arguments).await
        },
        _ => Err((-32602, format!("unknown tool: {name}"))),
    }
}

pub(crate) fn map_learning_pub(e: LearningError) -> (i32, String) {
    map_learning(e)
}

pub(crate) fn err_pub(code: &str, message: &str, retry: bool) -> (i32, String) {
    let _ = code;
    let _ = retry;
    (-32000, message.to_string())
}

fn map_learning(e: LearningError) -> (i32, String) {
    match e {
        LearningError::Conflict => (
            -32000,
            "conflict_retry: the data changed, retry".to_string(),
        ),
        LearningError::NoData => (
            -32000,
            "not_found: the user has no learning data yet".to_string(),
        ),
        LearningError::Domain(message) => (-32000, format!("invalid_argument: {message}")),
        LearningError::Session(_) | LearningError::Record(_) => (
            -32000,
            "upstream_unavailable: TrailBase is unreachable".to_string(),
        ),
    }
}

fn limit(arguments: &Value, default: usize) -> usize {
    arguments
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 200))
        .unwrap_or(default)
}

fn profile(user: &User) -> Value {
    let totals = user.knowledge_set().study_totals();
    json!({
        "level": format!("{:?}", user.current_japanese_level()),
        "native_language": format!("{:?}", user.native_language()),
        "daily_load": i32::from(*user.daily_load()),
        "cards_total": totals.total,
        "cards_new_remaining": totals.new_remaining,
        "imported_sets": user.imported_sets().len(),
    })
}

fn stats(user: &User, limit: usize) -> Value {
    let totals: StudyTotals = user.knowledge_set().study_totals();
    let history = user.knowledge_set().lesson_history();
    let days: Vec<Value> = history
        .iter()
        .rev()
        .take(limit)
        .map(|item| {
            json!({
                "at": item.timestamp().to_rfc3339(),
                "reviews": item.total_ratings(),
                "good": item.positive_ratings(),
                "again": item.negative_ratings(),
                "new": item.new_cards_studied_today(),
            })
        })
        .collect();
    json!({
        "totals": { "cards": totals.total, "new_remaining": totals.new_remaining },
        "days": days,
    })
}

fn due_cards(user: &User, limit: usize) -> Vec<&StudyCard> {
    let mut due: Vec<&StudyCard> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| card.memory().is_due())
        .collect();
    due.sort_by_key(|card| {
        card.memory()
            .next_review_date()
            .copied()
            .unwrap_or_default()
    });
    due.truncate(limit);
    due
}

fn all_cards(user: &User) -> impl Iterator<Item = &StudyCard> {
    user.knowledge_set().study_cards().values()
}

pub(crate) fn card_kind(card: &origa::domain::Card) -> &'static str {
    match card {
        origa::domain::Card::Vocabulary(_) => "vocabulary",
        origa::domain::Card::Kanji(_) => "kanji",
        origa::domain::Card::Grammar(_) => "grammar",
        origa::domain::Card::Phrase(_) => "phrase",
        origa::domain::Card::Counter(_) => "counter",
        origa::domain::Card::Example(_) => "example",
    }
}

fn card_json(card: &StudyCard) -> Value {
    json!({
        "id": card.card_id().to_string(),
        "kind": card_kind(card.card()),
        "content_key": card.card().content_key(),
        "is_new": card.is_new(),
        "due": card.memory().is_due(),
    })
}

/// Scopes a token may carry, for the gate and the metadata document.
pub fn scopes() -> Vec<String> {
    SCOPES.iter().map(|scope| scope.to_string()).collect()
}

/// Kept for callers that render the tool list against a catalog.
pub fn catalog_names() -> Vec<&'static str> {
    schemas().iter().map(|(name, ..)| *name).collect()
}
