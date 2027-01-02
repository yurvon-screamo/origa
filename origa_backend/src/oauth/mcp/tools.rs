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
use origa::domain::{
    Card, DailyLoad, RateMode, Rating, RatingContext, StudyCard, StudyTotals, User,
};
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

/// The tool names, pinned against `schemas()` by a unit test below:
/// the analytics wrapper checks membership per call and must not
/// rebuild every JSON schema to do it.
const TOOL_NAMES: [&str; 22] = [
    "get_profile",
    "get_stats",
    "get_due_queue",
    "get_user_material",
    "search_grammar_rules",
    "rate_card",
    "set_goal",
    "get_insights",
    "get_error_breakdown",
    "get_readiness_forecast",
    "check_text_coverage",
    "mine_text",
    "check_writing",
    "get_situation_set",
    "get_load_plan",
    "create_mock_test",
    "submit_mock_test",
    "add_material",
    "commit_cards",
    "import_set",
    "save_school_lesson",
    "list_sets",
];

fn known_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

fn schemas() -> Vec<(&'static str, &'static str, &'static str, Value)> {
    let period =
        json!({"type":"object","properties":{"from":{"type":"string"},"to":{"type":"string"}}});
    let page = json!({"limit":{"type":"integer","minimum":1,"maximum":200,"default":50},"cursor":{"type":"string"}});
    let level = json!({"type":"string","enum":["N5","N4","N3","N2","N1"]});
    let material = json!({"type":"object","properties":{
        "kind":{"type":"string","enum":["vocabulary","kanji","grammar","counter"],"default":"vocabulary"},
        "surface":{"type":"string","description":"the word, the kanji or the counter suffix; omitted for grammar"},
        "grammar_rule_id":{"type":"string","description":"the rule ULID, for kind grammar"}},
        "required":["kind"]});
    vec![
        (
            "get_profile",
            "read",
            "The user's profile: level, native language, daily load (name and new cards per day), totals and imported sets. `cards_total` excludes phrase cards; `cards_total_including_phrases` and `cards_by_kind` name the full coverage.",
            json!({"type":"object","properties":{}}),
        ),
        (
            "get_stats",
            "read",
            "Study totals and the daily review history aggregated by UTC day, newest first (`reviews` is always good + again); `period` is {from, to} as YYYY-MM-DD and fills missing days with zero rows; pages by `cursor`.",
            json!({"type":"object","properties":{"period":period,"limit":page["limit"],"cursor":page["cursor"]}}),
        ),
        (
            "get_due_queue",
            "read",
            "Cards due at `date` (default: today, UTC; YYYY-MM-DD) in buckets: due_today first, then overdue backlog, then new cards only with `include_new=true` (default false). Optional `kind` filter. Bucket counts subtract only the unplayable cards this page's scan reached, so on later pages they can drop; `count` is the raw issuable total. Pages by `cursor`.",
            json!({"type":"object","properties":{"date":{"type":"string"},"kind":{"type":"string","enum":["vocabulary","kanji","grammar","phrase","counter","example"]},"include_new":{"type":"boolean","default":false},"limit":page["limit"],"cursor":page["cursor"]}}),
        ),
        (
            "get_user_material",
            "read",
            "The user's own cards by kind and status, with front and back; the response carries `total` and `status_definitions` for the status filter; pages by `cursor`.",
            json!({"type":"object","properties":{"kind":{"type":"string","enum":["vocabulary","kanji","grammar","phrase","counter","example"]},"status":{"type":"string","enum":["all","new","learning","learned","hard","leech"],"default":"all"},"limit":page["limit"],"cursor":page["cursor"]}}),
        ),
        (
            "search_grammar_rules",
            "read",
            "Grammar rules by pattern or keyword substring and an optional JLPT level; returns rule ids to pass to add_material; pages by `cursor`.",
            json!({"type":"object","properties":{"query":{"type":"string"},"level":level,"limit":page["limit"],"cursor":page["cursor"]}}),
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
            "Set the daily load: `daily_load` (minimal..maximum) or `minutes_per_day` (mapped onto it).",
            json!({"type":"object","properties":{"daily_load":{"type":"string","enum":["minimal","light","medium","hard","heavy","maximum"]},"minutes_per_day":{"type":"integer","minimum":1}}}),
        ),
        (
            "get_insights",
            "read",
            "Accuracy by card kind and the weak cards with repeated lapses; `period` is {from, to} as YYYY-MM-DD.",
            json!({"type":"object","properties":{"period":period}}),
        ),
        (
            "get_error_breakdown",
            "read",
            "Cards grouped by kind or by reason (leech: lapses >= 3, young: reps <= 2, mature: otherwise); each group carries `cards_share` and `lapses_share` of the totals.",
            json!({"type":"object","properties":{"group_by":{"type":"string","enum":["card_kind","reason"],"default":"card_kind"}}}),
        ),
        (
            "get_readiness_forecast",
            "read",
            "JLPT coverage up to a target level with a projected ready date at the current daily load (see `assumed_minutes_per_day`); gaps page by `gaps_cursor`.",
            json!({"type":"object","properties":{"target_jlpt":level,"gaps_cursor":{"type":"string"}},"required":["target_jlpt"]}),
        ),
        (
            "check_text_coverage",
            "read",
            "How much of a text the user's vocabulary already covers (`coverage_pct` over word forms) and kanji covers separately (`kanji_coverage_pct` over distinct kanji).",
            json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}),
        ),
        (
            "mine_text",
            "read",
            "Unknown words of a text proposed as new cards, most frequent first, with readings and translations; proper nouns only with `include_proper_nouns=true`; writes nothing; pages by `cursor`.",
            json!({"type":"object","properties":{"text":{"type":"string"},"include_proper_nouns":{"type":"boolean","default":false},"limit":page["limit"],"cursor":page["cursor"]},"required":["text"]}),
        ),
        (
            "check_writing",
            "read",
            "Unknown words in the user's writing proposed as cards (scope `unknown_words_only`; grammar is not checked).",
            json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}),
        ),
        (
            "get_situation_set",
            "read",
            "The user's own cards matching a situation by exact word: interview, doctor, city_office, travel or custom text; an empty result says so instead of filler.",
            json!({"type":"object","properties":{"situation":{"type":"string","enum":["interview","doctor","city_office","travel","custom"],"default":"custom"},"custom_text":{"type":"string"}}}),
        ),
        (
            "get_load_plan",
            "read",
            "Daily new-card load that fits the minutes per day and reaches the target level (2 minutes per new card).",
            json!({"type":"object","properties":{"minutes_per_day":{"type":"integer","minimum":1},"target_jlpt":level},"required":["minutes_per_day","target_jlpt"]}),
        ),
        (
            "create_mock_test",
            "write",
            "Write scope required. A mock test from weak cards and the uncovered part of a JLPT level; returns questions only (answers stay server-side) plus a test_id to pass to submit_mock_test.",
            json!({"type":"object","properties":{"target_jlpt":level,"size":{"type":"integer","minimum":1,"maximum":40,"default":20}},"required":["target_jlpt"]}),
        ),
        (
            "submit_mock_test",
            "write",
            "Submit answers of a mock test created by create_mock_test, once; correct rates good, wrong rates again.",
            json!({"type":"object","properties":{"test_id":{"type":"string"},"answers":{"type":"array","items":{"type":"object","properties":{"id":{"type":"string"},"correct":{"type":"boolean"}},"required":["id","correct"]}}},"required":["test_id","answers"]}),
        ),
        (
            "add_material",
            "write",
            "Add material as new cards (at most 50): kind vocabulary (surface = word), kanji (surface = the kanji), grammar (grammar_rule_id), counter (surface = suffix).",
            json!({"type":"object","properties":{"items":{"type":"array","items":material,"maxItems":50}},"required":["items"]}),
        ),
        (
            "commit_cards",
            "write",
            "Commit proposed cards from mining or writing checks (at most 50): the card_proposal objects as returned.",
            json!({"type":"object","properties":{"cards":{"type":"array","items":material,"maxItems":50}},"required":["cards"]}),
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
            "Well-known sets loaded on the server: id, title, kind, size and import flag, plus `loaded_total` and `imported_count`; pages by `cursor`.",
            json!({"type":"object","properties":{"limit":page["limit"],"cursor":page["cursor"]}}),
        ),
    ]
}

/// Runs one tool call; the outcome carries the error code for the audit.
/// Every exit writes one analytics event (task origa#3593) beside the
/// audit row; the raw name of an unknown tool never enters the event.
pub async fn call(
    app: &crate::http::AppState,
    caller: &Caller,
    params: &Value,
) -> Result<ToolOutcome, (i32, String)> {
    let mut event = crate::analytics::Event::new("mcp_tool_call", "/mcp");
    let result = call_inner(app, caller, params).await;
    let known_name = params
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| known_tool(name));
    match &result {
        Ok(outcome) => {
            if let Some(code) = outcome.1 {
                event.outcome = crate::analytics::Outcome::Error;
                event.error_code = Some(code.to_string());
            }
        },
        Err(_) => {
            event.outcome = crate::analytics::Outcome::Error;
            event.error_code = Some("invalid_argument".to_string());
        },
    }
    event.subject = Some(caller.subject.clone());
    event.client_id = Some(caller.client_id.clone());
    event.language = Some(caller.lang.code().to_string());
    event.data = crate::analytics::EventData::tool(known_name.unwrap_or("unknown"));
    app.oauth.analytics.emit(&app.oauth, event).await;
    result
}

async fn call_inner(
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
    // A chat-only account has no learning row until its first call.
    if let Err(error) = app
        .learning
        .ensure(&caller.subject, native_language(caller.lang))
        .await
        .map_err(map_learning)
    {
        audit(app, caller, name, Some(error.code)).await;
        return Ok(ToolOutcome(tool_error(&error), Some(error.code)));
    }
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
            let include_new = arguments
                .get("include_new")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let (day, due_today, backlog, fresh) = queue_buckets(&snapshot.user, arguments);
            let new_count = fresh.len();
            let mut issuable: Vec<(&StudyCard, &'static str)> = due_today
                .iter()
                .map(|card| (*card, "due_today"))
                .chain(backlog.iter().map(|card| (*card, "backlog")))
                .collect();
            if include_new {
                issuable.extend(fresh.iter().map(|card| (*card, "new")));
            }
            let raw_total = issuable.len();
            // Scan forward from the cursor, loading detail chunks only for
            // cards the scan reaches, until the page is full (task #3582
            // slice 3). Unplayable cards are skipped and counted, never
            // emitted with an empty side.
            let mut cards: Vec<Value> = Vec::new();
            let mut unplayable_skipped = 0usize;
            let mut skipped_today = 0usize;
            let mut skipped_backlog = 0usize;
            let mut idx = offset;
            while idx < issuable.len() && cards.len() < limit {
                let (card, bucket) = issuable[idx];
                crate::dictionary::ensure_chunks(&app.dictionary_source, &[card]).await;
                let value = card_json(card, &lang);
                if is_playable_card(&value) {
                    let mut value = value;
                    value["queue_bucket"] = json!(bucket);
                    cards.push(value);
                } else {
                    unplayable_skipped += 1;
                    match bucket {
                        "due_today" => skipped_today += 1,
                        "backlog" => skipped_backlog += 1,
                        _ => {},
                    }
                }
                idx += 1;
            }
            let next = next_cursor(idx, raw_total);
            Ok(ok(
                json!({
                    "cards": cards,
                    "count": raw_total,
                    "date": day.to_string(),
                    "day_boundary": "utc",
                    "due_today_count": due_today.len() - skipped_today,
                    "backlog_count": backlog.len() - skipped_backlog,
                    "new_count": new_count,
                    "unplayable_skipped": unplayable_skipped,
                    "next_cursor": next,
                }),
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
            let total = cards.len();
            let next = next_cursor(offset + limit, total);
            let page_cards: Vec<&StudyCard> = cards.into_iter().skip(offset).take(limit).collect();
            crate::dictionary::ensure_chunks(&app.dictionary_source, &page_cards).await;
            let items: Vec<Value> = page_cards
                .iter()
                .map(|card| card_json(card, &lang))
                .collect();
            Ok(ok(
                json!({
                    "cards": items,
                    "total": total,
                    "status_definitions": status_definitions(),
                    "next_cursor": next,
                }),
                &snapshot.snapshot_at,
            ))
        },
        "rate_card" => {
            let id = arguments
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| ToolError::new("invalid_argument", "id is required", false))?;
            let wanted: Ulid = id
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
            // One read, one write: the row the update loads tells whether
            // the card exists.
            let found = store
                .update(&caller.subject, move |user| {
                    if user.knowledge_set().get_card(wanted).is_none() {
                        return Ok(false);
                    }
                    user.rate_card(
                        wanted,
                        rating,
                        RateMode::StandardLesson,
                        RatingContext::Explicit,
                    )
                    .map(|_| true)
                })
                .await
                .map_err(map_learning)?;
            if !found {
                return Err(ToolError::new(
                    "not_found",
                    format!("no card with id {id}"),
                    false,
                ));
            }
            let snapshot = store.read(&caller.subject).await.map_err(map_learning)?;
            let lang = *snapshot.user.native_language();
            let found = snapshot.user.knowledge_set().get_card(wanted);
            if let Some(card) = found {
                crate::dictionary::ensure_chunks(&app.dictionary_source, &[card]).await;
            }
            let card = found
                .map(|card| card_json(card, &lang))
                .unwrap_or_else(|| json!({ "id": id }));
            Ok(ok(card, &snapshot.snapshot_at))
        },
        "set_goal" => {
            // The app stores only the daily load; a target level or date
            // is not stored, so it is refused instead of echoed back.
            for unused in ["target_jlpt", "target_date"] {
                if arguments.get(unused).is_some() {
                    return Err(ToolError::new(
                        "invalid_argument",
                        format!("{unused} is not stored by the app; use get_load_plan for a plan"),
                        false,
                    ));
                }
            }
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
        "list_sets" => super::extended::list_sets(app, &caller.subject, arguments).await,
        "search_grammar_rules" => {
            super::extended::search_grammar_rules(store, &caller.subject, arguments).await
        },
        "get_insights" => {
            super::extended::insights(store, &app.dictionary_source, &caller.subject, arguments)
                .await
        },
        "get_error_breakdown" => {
            super::extended::error_breakdown(
                store,
                &app.dictionary_source,
                &caller.subject,
                arguments,
            )
            .await
        },
        "get_readiness_forecast" => {
            super::extended::readiness_forecast(store, &caller.subject, arguments).await
        },
        "get_load_plan" => super::extended::load_plan(store, &caller.subject, arguments).await,
        "create_mock_test" => super::extended::create_mock_test(app, caller, arguments).await,
        "submit_mock_test" => super::extended::submit_mock_test(app, caller, arguments).await,
        "get_situation_set" => {
            super::extended::situation_set(
                store,
                &app.dictionary_source,
                &caller.subject,
                arguments,
            )
            .await
        },
        _ => Err(ToolError::new(
            "invalid_argument",
            format!("unknown tool: {name}"),
            false,
        )),
    }
}

/// The native language of a learning row created for a chat account.
fn native_language(lang: crate::oauth::lang::Lang) -> origa::domain::NativeLanguage {
    use crate::oauth::lang::Lang;
    use origa::domain::NativeLanguage;
    match lang {
        Lang::Ru => NativeLanguage::Russian,
        Lang::Ko => NativeLanguage::Korean,
        Lang::Vi => NativeLanguage::Vietnamese,
        Lang::En | Lang::Ja => NativeLanguage::English,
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
pub fn page(arguments: &Value) -> (usize, usize) {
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

pub fn next_cursor(next_offset: usize, total: usize) -> Value {
    if next_offset < total {
        json!(next_offset.to_string())
    } else {
        Value::Null
    }
}

/// Whether a history item falls into `period` ({from, to}, YYYY-MM-DD, inclusive).
pub fn in_period(arguments: &Value, item_date: chrono::NaiveDate) -> bool {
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

/// Cards per kind over all study cards, phrases included: the same source
/// `get_insights` counts from, so the numbers agree across tools (task
/// #3582 slice 4).
pub fn cards_by_kind(user: &User) -> std::collections::BTreeMap<&'static str, usize> {
    let mut by_kind: std::collections::BTreeMap<&'static str, usize> = Default::default();
    for card in user.knowledge_set().study_cards().values() {
        *by_kind.entry(card_kind(card.card())).or_default() += 1;
    }
    by_kind
}

fn daily_load_name(load: DailyLoad) -> &'static str {
    match load {
        DailyLoad::Minimal => "minimal",
        DailyLoad::Light => "light",
        DailyLoad::Medium => "medium",
        DailyLoad::Hard => "hard",
        DailyLoad::Heavy => "heavy",
        DailyLoad::Maximum => "maximum",
    }
}

fn profile(user: &User) -> Value {
    let totals = user.knowledge_set().study_totals();
    let by_kind = cards_by_kind(user);
    let including_phrases: usize = by_kind.values().sum();
    let mut imported: Vec<&String> = user.imported_sets().iter().collect();
    imported.sort();
    json!({
        "level": format!("{:?}", user.current_japanese_level()),
        "native_language": format!("{:?}", user.native_language()),
        "daily_load": i32::from(*user.daily_load()),
        "daily_load_name": daily_load_name(*user.daily_load()),
        "new_cards_per_day": user.daily_load().new_cards_per_day(),
        // `cards_total` keeps the domain semantics (phrases excluded);
        // the inclusive number and the per-kind split name the coverage.
        "cards_total": totals.total,
        "cards_total_including_phrases": including_phrases,
        "cards_by_kind": by_kind,
        "cards_new_remaining": totals.new_remaining,
        "imported_sets": user.imported_sets().len(),
        "imported_set_ids": imported,
    })
}

/// One aggregated UTC day of review history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DayRow {
    day: chrono::NaiveDate,
    good: usize,
    again: usize,
    new: u32,
}

/// Aggregates raw (day, good, again, new) items into one row per UTC day,
/// newest first (task #3582 slice 4): a synced history can carry several
/// items for one day, and the stored per-item total is not trusted, so
/// `reviews` is always good + again at the call site. When `fill` names a
/// period, missing days inside it appear as zero rows. The fill is capped
/// at about ten years of days so a pathological period cannot build an
/// unbounded vec.
fn aggregate_days(
    items: impl IntoIterator<Item = (chrono::NaiveDate, usize, usize, u32)>,
    fill: Option<(chrono::NaiveDate, chrono::NaiveDate)>,
) -> Vec<DayRow> {
    let mut by_day: std::collections::BTreeMap<chrono::NaiveDate, DayRow> = Default::default();
    for (day, good, again, new) in items {
        let row = by_day.entry(day).or_insert(DayRow {
            day,
            good: 0,
            again: 0,
            new: 0,
        });
        row.good += good;
        row.again += again;
        row.new += new;
    }
    if let Some((from, to)) = fill {
        let span = (to - from).num_days();
        if (0..=3662).contains(&span) {
            let mut day = from;
            while day <= to {
                by_day.entry(day).or_insert(DayRow {
                    day,
                    good: 0,
                    again: 0,
                    new: 0,
                });
                day += chrono::Duration::days(1);
            }
        }
    }
    by_day.into_values().rev().collect()
}

fn stats(user: &User, arguments: &Value, limit: usize, offset: usize) -> Value {
    let totals: StudyTotals = user.knowledge_set().study_totals();
    let by_kind = cards_by_kind(user);
    let including_phrases: usize = by_kind.values().sum();
    let fill = arguments.get("period").and_then(|period| {
        let parse = |bound: &str| {
            period
                .get(bound)
                .and_then(Value::as_str)
                .and_then(|day| chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
        };
        Some((parse("from")?, parse("to")?))
    });
    let rows = aggregate_days(
        user.knowledge_set()
            .lesson_history()
            .iter()
            .filter(|item| in_period(arguments, item.timestamp().date_naive()))
            .map(|item| {
                (
                    item.timestamp().date_naive(),
                    item.positive_ratings(),
                    item.negative_ratings(),
                    item.new_cards_studied_today(),
                )
            }),
        fill,
    );
    let days: Vec<Value> = rows
        .iter()
        .skip(offset)
        .take(limit)
        .map(|row| {
            json!({
                "day": row.day.to_string(),
                "reviews": row.good + row.again,
                "good": row.good,
                "again": row.again,
                "new": row.new,
            })
        })
        .collect();
    let next = next_cursor(offset + limit, rows.len());
    json!({
        "totals": {
            "cards": totals.total,
            "cards_total_including_phrases": including_phrases,
            "cards_by_kind": by_kind,
            "new_remaining": totals.new_remaining,
        },
        "days": days,
        "day_boundary": "utc",
        "next_cursor": next,
    })
}

/// The day queue in three buckets for `date` (YYYY-MM-DD, UTC; default
/// today): due that day first, then overdue backlog, then today's new
/// cards up to the daily budget (task #3582 slice 3). The `kind` argument
/// filters every bucket; `new` is the exact set `include_new=true` adds,
/// capped by `daily_new_remaining`. Sorting is total (due time, then card
/// id) so cursor paging is stable across calls.
fn queue_buckets<'a>(
    user: &'a User,
    arguments: &Value,
) -> (
    chrono::NaiveDate,
    Vec<&'a StudyCard>,
    Vec<&'a StudyCard>,
    Vec<&'a StudyCard>,
) {
    let day = arguments
        .get("date")
        .and_then(Value::as_str)
        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .unwrap_or_else(|| chrono::Utc::now().date_naive());
    let until = day
        .and_hms_opt(23, 59, 59)
        .map(|end| chrono::DateTime::from_naive_utc_and_offset(end, chrono::Utc))
        .unwrap_or_else(chrono::Utc::now);
    let kind = arguments.get("kind").and_then(Value::as_str);
    let by_kind = |card: &&StudyCard| kind.is_none() || kind == Some(card_kind(card.card()));
    let mut due_today: Vec<&StudyCard> = Vec::new();
    let mut backlog: Vec<&StudyCard> = Vec::new();
    for card in user.knowledge_set().study_cards().values().filter(by_kind) {
        if !card.memory().is_due() {
            continue;
        }
        let due_at = card.memory().next_review_date().copied();
        if due_at.is_some_and(|due_at| due_at > until) {
            continue;
        }
        match due_at {
            Some(due_at) if due_at.date_naive() < day => backlog.push(card),
            _ => due_today.push(card),
        }
    }
    let by_due = |a: &&StudyCard, b: &&StudyCard| {
        a.memory()
            .next_review_date()
            .cmp(&b.memory().next_review_date())
            .then_with(|| a.card_id().to_string().cmp(&b.card_id().to_string()))
    };
    due_today.sort_by(by_due);
    backlog.sort_by(by_due);
    let mut fresh: Vec<&StudyCard> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| card.is_new())
        .filter(by_kind)
        .take(user.daily_new_remaining())
        .collect();
    fresh.sort_by_key(|card| card.card_id().to_string());
    (day, due_today, backlog, fresh)
}

fn all_cards(user: &User) -> impl Iterator<Item = &StudyCard> {
    user.knowledge_set().study_cards().values()
}

/// Definitions of the `status` filter values, exactly the enum
/// `matches_status` implements (task #3582 slice 4). Definitions of
/// values outside the filter (young, mature) live in `get_error_breakdown`,
/// whose reason grouping defines them.
fn status_definitions() -> Value {
    json!({
        "all": "no status filter",
        "new": "new card, never reviewed",
        "learning": "reviewed but not yet known",
        "learned": "known card",
        "hard": "lapses >= 1",
        "leech": "lapses >= 3",
    })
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
/// FSRS status and due time (plan, appendix A). Kind-specific fields ride
/// along (task #3582 slice 1): vocabulary translations as a list with the
/// furigana reading, kanji on/kun readings, every counter binding,
/// grammar examples, the example card's word. `back` stays the joined
/// string for compatibility.
pub fn card_json(card: &StudyCard, lang: &origa::domain::NativeLanguage) -> Value {
    let front = card
        .card()
        .question(lang)
        .map(|q| q.text().to_string())
        .unwrap_or_default();
    let answer = card.card().answer(lang).ok();
    let back = answer
        .as_ref()
        .map(|a| a.text_projection())
        .unwrap_or_default();
    let status = if card.is_new() {
        "new"
    } else if card.memory().is_known_card() {
        "learned"
    } else {
        "learning"
    };
    let mut value = json!({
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
    });
    if let Some(answer) = &answer {
        value["answers"] = json!(
            answer
                .translations()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        if let Some(description) = answer.description() {
            value["description"] = json!(description);
        }
    }
    match card.card() {
        Card::Vocabulary(vocab) => {
            if let Some(reading) = word_reading(vocab.word().text()) {
                value["reading"] = json!(reading);
            }
        },
        Card::Kanji(kanji) => {
            if let Ok(info) = origa::dictionary::kanji::get_kanji_info(kanji.kanji().text()) {
                value["on_readings"] = json!(info.on_readings());
                value["kun_readings"] = json!(info.kun_readings());
            }
        },
        Card::Counter(counter) => {
            if let Some(entry) = origa::dictionary::counters::get_counter(counter.suffix()) {
                value["readings"] = json!(
                    entry
                        .readings()
                        .iter()
                        .map(|r| json!({ "number": r.number(), "reading": r.reading() }))
                        .collect::<Vec<_>>()
                );
            }
        },
        Card::Grammar(grammar) => {
            if let Ok(examples) = grammar.examples(lang) {
                let text = examples.text_projection();
                if !text.is_empty() {
                    value["examples"] = json!(text);
                }
            }
        },
        Card::Example(example) => {
            value["word"] = json!(example.word());
            if let Some(detail) =
                origa::dictionary::example::get_cached_example_detail(example.sentence_id())
            {
                value["front"] = json!(detail.text);
                value["back"] = json!(detail.translation(lang).unwrap_or_default());
            }
        },
        Card::Phrase(_) => {},
    }
    value
}

/// The hiragana reading of a word from the loaded furigana dictionary.
pub(crate) fn word_reading(word: &str) -> Option<String> {
    origa::dictionary::furigana_dict::get_furigana_dict()?
        .lookup_word(word)
        .into_iter()
        .next()
        .map(|entry| entry.reading)
        .filter(|reading| !reading.is_empty())
}

/// Whether a projected card can be shown to the user: both sides present
/// and different (task #3582 slice 1). An example card without its detail
/// projects the word on both sides and fails here.
pub fn is_playable_card(value: &Value) -> bool {
    let front = value["front"].as_str().unwrap_or_default();
    let back = value["back"].as_str().unwrap_or_default();
    !front.trim().is_empty() && !back.trim().is_empty() && front != back
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_pin_matches_the_schemas() {
        let schema_names: Vec<&str> = schemas().iter().map(|(name, ..)| *name).collect();
        assert_eq!(schema_names, TOOL_NAMES);
    }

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
    fn playable_needs_both_sides_present_and_different() {
        assert!(is_playable_card(&json!({ "front": "猫", "back": "cat" })));
        assert!(!is_playable_card(&json!({ "front": "", "back": "cat" })));
        assert!(!is_playable_card(&json!({ "front": "猫", "back": "" })));
        assert!(!is_playable_card(&json!({ "front": "猫", "back": "猫" })));
        assert!(!is_playable_card(&json!({})));
    }

    #[test]
    fn aggregate_days_sums_duplicate_days_and_fills_the_period() {
        let day = |d: u32| chrono::NaiveDate::from_ymd_opt(2027, 1, d).expect("date");
        let rows = aggregate_days(
            [(day(1), 2, 1, 3), (day(1), 3, 2, 1), (day(3), 0, 1, 0)],
            Some((day(1), day(3))),
        );
        assert_eq!(rows.len(), 3);
        // Newest first; the duplicated day is one summed row.
        assert_eq!(rows[0].day, day(3));
        assert_eq!(
            rows[1],
            DayRow {
                day: day(2),
                good: 0,
                again: 0,
                new: 0
            }
        );
        assert_eq!(
            rows[2],
            DayRow {
                day: day(1),
                good: 5,
                again: 3,
                new: 4
            }
        );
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
