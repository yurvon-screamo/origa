//! MCP tools over the existing domain (task origa#3165, slices 4-6).
//! Every call reads the user's row through the learning store; writes go
//! through the same update path. Scopes: `read` for reads, `review` for
//! rating, `write` for material and goals.
//!
//! Answer contract (plan, appendix A): success is
//! `{ ok: true, data, snapshot_at }`, failure is
//! `{ ok: false, error: { code, message, retry } }`, both delivered as a
//! tool result (`structuredContent` plus a text mirror), never as a
//! JSON-RPC error. Lists page by `cursor` / `next_cursor`.

use super::Caller;
use crate::learning::LearningError;
use origa::domain::{DailyLoad, RateMode, Rating, RatingContext, StudyCard, StudyTotals, User};
use serde_json::{Value, json};
use ulid::Ulid;

/// A tool failure as the caller sees it.
#[derive(Debug, Clone)]
pub struct ToolError {
    pub code: &'static str,
    pub message: String,
    pub retry: bool,
}

impl ToolError {
    pub fn new(code: &'static str, message: impl Into<String>, retry: bool) -> Self {
        Self {
            code,
            message: message.into(),
            retry,
        }
    }

    /// The protocol-level failures (unknown tool, bad request) stay JSON-RPC.
    pub fn protocol(message: impl Into<String>) -> (i32, String) {
        (-32602, message.into())
    }
}

pub type ToolResult = Result<Value, ToolError>;

/// A resolved tool call: the result value plus the error code for the audit.
pub struct ToolOutcome(pub Value, pub Option<&'static str>);

pub fn tool_error(error: &ToolError) -> Value {
    json!({
        "content": [{ "type": "text", "text": error.message }],
        "isError": true,
        "structuredContent": { "ok": false, "error": {
            "code": error.code, "message": error.message, "retry": error.retry
        } }
    })
}

pub fn ok(data: Value, snapshot_at: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": data.to_string() }],
        "structuredContent": { "ok": true, "data": data, "snapshot_at": snapshot_at }
    })
}

/// Domain and store failures to tool error codes (plan, section 5).
pub fn map_learning(e: LearningError) -> ToolError {
    match e {
        LearningError::Conflict => ToolError::new(
            "conflict_retry",
            "the data changed during the update, retry",
            true,
        ),
        LearningError::NoData => ToolError::new(
            "not_found",
            "the user has no learning data yet; open the app once or import a set",
            false,
        ),
        LearningError::Domain(message) => ToolError::new("invalid_argument", message, false),
        LearningError::Session(crate::sessions::SessionError::RefreshRejected)
        | LearningError::Session(crate::sessions::SessionError::Missing) => ToolError::new(
            "unauthenticated",
            "the TrailBase session is gone; connect Origa again",
            false,
        ),
        LearningError::Session(_) | LearningError::Record(_) => ToolError::new(
            "upstream_unavailable",
            "TrailBase is unreachable right now",
            true,
        ),
    }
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

/// Runs one tool call; the outcome carries the error code for the audit.
pub async fn call(
    app: &crate::http::AppState,
    caller: &Caller,
    params: &Value,
) -> Result<ToolOutcome, (i32, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::protocol("tools/call needs a name"))?;
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let schemas = schemas();
    let Some((_, scope, _, _)) = schemas.iter().find(|(tool, ..)| *tool == name) else {
        return Err(ToolError::protocol(format!("unknown tool: {name}")));
    };
    if !caller.has_scope(scope) {
        audit(app, caller, name, Some("forbidden_scope")).await;
        return Ok(ToolOutcome(
            tool_error(&ToolError::new(
                "forbidden_scope",
                "the token does not carry the scope needed by this tool",
                false,
            )),
            Some("forbidden_scope"),
        ));
    }
    match execute(app, caller, name, &arguments).await {
        Ok(value) => {
            audit(app, caller, name, None).await;
            Ok(ToolOutcome(value, None))
        },
        Err(error) => {
            audit(app, caller, name, Some(error.code)).await;
            Ok(ToolOutcome(tool_error(&error), Some(error.code)))
        },
    }
}

/// One audit row per tool call: subject, client, scopes, tool, result code.
async fn audit(app: &crate::http::AppState, caller: &Caller, tool: &str, code: Option<&str>) {
    let Ok(client) = app.db.pool().get().await else {
        tracing::warn!("audit: no database connection");
        return;
    };
    let detail = json!({ "scopes": caller.scopes, "code": code });
    if let Err(e) = client
        .execute(
            "INSERT INTO audit_log (at, trailbase_id, client_id, event, detail)
             VALUES (now(), $1, $2, $3, $4)",
            &[&caller.subject, &caller.client_id, &tool, &detail],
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
            let (limit, offset) = page(arguments);
            Ok(ok(
                stats(&snapshot.user, arguments, limit, offset),
                &snapshot.snapshot_at,
            ))
        },
        "get_due_queue" => {
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let (limit, offset) = page(arguments);
            let lang = *snapshot.user.native_language();
            let due = due_cards(&snapshot.user);
            let count = due.len();
            let next = next_cursor(offset + limit, count);
            let cards: Vec<Value> = due
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(|card| card_json(card, &lang))
                .collect();
            Ok(ok(
                json!({ "cards": cards, "count": count, "next_cursor": next }),
                &snapshot.snapshot_at,
            ))
        },
        "get_user_material" => {
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let (limit, offset) = page(arguments);
            let lang = *snapshot.user.native_language();
            let kind = arguments.get("kind").and_then(Value::as_str);
            let status = arguments
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("all");
            let cards: Vec<&StudyCard> = all_cards(&snapshot.user)
                .filter(|card| kind.is_none() || kind == Some(card_kind(card.card())))
                .filter(|card| matches_status(card, status))
                .collect();
            let next = next_cursor(offset + limit, cards.len());
            let items: Vec<Value> = cards
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(|card| card_json(card, &lang))
                .collect();
            Ok(ok(
                json!({ "cards": items, "next_cursor": next }),
                &snapshot.snapshot_at,
            ))
        },
        "rate_card" => {
            let id = arguments
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| ToolError::new("invalid_argument", "id is required", false))?;
            let card_id: Ulid = id
                .parse()
                .map_err(|_| ToolError::new("invalid_argument", "id is not a card ULID", false))?;
            let rating = match arguments.get("rating").and_then(Value::as_str) {
                Some("again") => Rating::Again,
                Some("good") => Rating::Good,
                _ => {
                    return Err(ToolError::new(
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
            let lang = *snapshot.user.native_language();
            let card = snapshot
                .user
                .knowledge_set()
                .get_card(card_id)
                .map(|card| card_json(card, &lang))
                .unwrap_or_else(|| json!({ "id": id }));
            Ok(ok(card, &snapshot.snapshot_at))
        },
        "set_goal" => {
            let load =
                if let Some(minutes) = arguments.get("minutes_per_day").and_then(Value::as_u64) {
                    load_for_minutes(minutes)
                } else {
                    match arguments.get("daily_load").and_then(Value::as_str) {
                        Some("minimal") => DailyLoad::Minimal,
                        Some("light") => DailyLoad::Light,
                        Some("medium") => DailyLoad::Medium,
                        Some("hard") => DailyLoad::Hard,
                        Some("heavy") => DailyLoad::Heavy,
                        Some("maximum") => DailyLoad::Maximum,
                        _ => {
                            return Err(ToolError::new(
                                "invalid_argument",
                                "daily_load or minutes_per_day is required",
                                false,
                            ));
                        },
                    }
                };
            store
                .update(&caller.subject, move |user| {
                    user.set_daily_load(load);
                    Ok(())
                })
                .await
                .map_err(map_learning)?;
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let mut data = profile(&snapshot.user);
            // Echoed for the bot to keep; the app stores only the daily load.
            if let Some(target) = arguments.get("target_jlpt") {
                data["target_jlpt"] = target.clone();
            }
            if let Some(date) = arguments.get("target_date") {
                data["target_date"] = date.clone();
            }
            Ok(ok(data, &snapshot.snapshot_at))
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
            super::extended::create_mock_test(app, &caller.subject, arguments).await
        },
        "submit_mock_test" => {
            super::extended::submit_mock_test(app, &caller.subject, arguments).await
        },
        "get_situation_set" => {
            super::extended::situation_set(store, &caller.subject, arguments).await
        },
        _ => Err(ToolError::new(
            "invalid_argument",
            format!("unknown tool: {name}"),
            false,
        )),
    }
}

fn load_for_minutes(minutes: u64) -> DailyLoad {
    match minutes {
        0..=10 => DailyLoad::Minimal,
        11..=20 => DailyLoad::Light,
        21..=35 => DailyLoad::Medium,
        36..=50 => DailyLoad::Hard,
        51..=70 => DailyLoad::Heavy,
        _ => DailyLoad::Maximum,
    }
}

/// `limit` (1..=200, default 50) and the `cursor` offset (a decimal string).
fn page(arguments: &Value) -> (usize, usize) {
    let limit = arguments
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 200))
        .unwrap_or(50);
    let offset = arguments
        .get("cursor")
        .and_then(Value::as_str)
        .and_then(|c| c.parse::<usize>().ok())
        .unwrap_or(0);
    (limit, offset)
}

fn next_cursor(next_offset: usize, total: usize) -> Value {
    if next_offset < total {
        json!(next_offset.to_string())
    } else {
        Value::Null
    }
}

/// Whether a history item falls into `period` ({from, to}, YYYY-MM-DD, inclusive).
fn in_period(arguments: &Value, item_date: chrono::NaiveDate) -> bool {
    let Some(period) = arguments.get("period") else {
        return true;
    };
    let within = |bound: &str| -> Option<bool> {
        period.get(bound).and_then(Value::as_str).and_then(|day| {
            chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d")
                .ok()
                .map(|d| {
                    if bound == "from" {
                        item_date >= d
                    } else {
                        item_date <= d
                    }
                })
        })
    };
    within("from").unwrap_or(true) && within("to").unwrap_or(true)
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

fn stats(user: &User, arguments: &Value, limit: usize, offset: usize) -> Value {
    let totals: StudyTotals = user.knowledge_set().study_totals();
    let history: Vec<&_> = user
        .knowledge_set()
        .lesson_history()
        .iter()
        .filter(|item| in_period(arguments, item.timestamp().date_naive()))
        .collect();
    let days: Vec<Value> = history
        .iter()
        .rev()
        .skip(offset)
        .take(limit)
        .map(|item| {
            json!({
                "day": item.timestamp().date_naive().to_string(),
                "reviews": item.total_ratings(),
                "good": item.positive_ratings(),
                "again": item.negative_ratings(),
                "new": item.new_cards_studied_today(),
            })
        })
        .collect();
    let next = next_cursor(offset + limit, history.len());
    json!({
        "totals": { "cards": totals.total, "new_remaining": totals.new_remaining },
        "days": days,
        "next_cursor": next,
    })
}

fn due_cards(user: &User) -> Vec<&StudyCard> {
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
    due
}

fn all_cards(user: &User) -> impl Iterator<Item = &StudyCard> {
    user.knowledge_set().study_cards().values()
}

fn matches_status(card: &StudyCard, status: &str) -> bool {
    match status {
        "new" => card.is_new(),
        "learned" => card.memory().is_known_card(),
        "learning" => !card.is_new() && !card.memory().is_known_card(),
        "hard" => card.memory().lapses() >= 1,
        "leech" => card.memory().lapses() >= 3,
        _ => true,
    }
}

pub fn card_kind(card: &origa::domain::Card) -> &'static str {
    match card {
        origa::domain::Card::Vocabulary(_) => "vocabulary",
        origa::domain::Card::Kanji(_) => "kanji",
        origa::domain::Card::Grammar(_) => "grammar",
        origa::domain::Card::Phrase(_) => "phrase",
        origa::domain::Card::Counter(_) => "counter",
        origa::domain::Card::Example(_) => "example",
    }
}

/// A card as the bot needs it: `front` and `back` in the user's language,
/// FSRS status and due time (plan, appendix A).
pub fn card_json(card: &StudyCard, lang: &origa::domain::NativeLanguage) -> Value {
    let front = card
        .card()
        .question(lang)
        .map(|q| q.text().to_string())
        .unwrap_or_default();
    let back = card
        .card()
        .answer(lang)
        .map(|a| a.text_projection())
        .unwrap_or_default();
    let status = if card.is_new() {
        "new"
    } else if card.memory().is_known_card() {
        "learned"
    } else {
        "learning"
    };
    json!({
        "id": card.card_id().to_string(),
        "kind": card_kind(card.card()),
        "front": front,
        "back": back,
        "content_key": card.card().content_key(),
        "status": status,
        "due": card.memory().is_due(),
        "due_at": card.memory().next_review_date().map(|d| d.to_rfc3339()),
        "is_new": card.is_new(),
        "lapses": card.memory().lapses(),
        "reps": card.memory().reps(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_reads_limit_and_decimal_cursor() {
        assert_eq!(page(&json!({ "limit": 10, "cursor": "20" })), (10, 20));
        assert_eq!(page(&json!({ "limit": 999 })), (200, 0));
        assert_eq!(page(&json!({ "cursor": "not-a-number" })), (50, 0));
    }

    #[test]
    fn next_cursor_is_null_at_the_end() {
        assert_eq!(next_cursor(50, 120), json!("50"));
        assert_eq!(next_cursor(120, 120), Value::Null);
    }

    #[test]
    fn minutes_map_onto_the_daily_load() {
        assert!(matches!(load_for_minutes(5), DailyLoad::Minimal));
        assert!(matches!(load_for_minutes(30), DailyLoad::Medium));
        assert!(matches!(load_for_minutes(90), DailyLoad::Maximum));
    }

    #[test]
    fn learning_errors_map_to_tool_codes() {
        let conflict = map_learning(LearningError::Conflict);
        assert_eq!(conflict.code, "conflict_retry");
        assert!(conflict.retry);
        let gone = map_learning(LearningError::Session(
            crate::sessions::SessionError::RefreshRejected,
        ));
        assert_eq!(gone.code, "unauthenticated");
        assert!(!gone.retry);
        let tool = tool_error(&gone);
        assert_eq!(tool["isError"], true);
        assert_eq!(
            tool["structuredContent"]["error"]["code"],
            "unauthenticated"
        );
    }
}
