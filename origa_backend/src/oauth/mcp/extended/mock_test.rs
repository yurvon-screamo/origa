//! Mock tests: create a test from the user's weak cards at a level,
//! submit answers against the stored copy, release the test row.

use super::super::tools::{ToolError, ToolResult, card_json, map_learning, ok};
use crate::dictionary;
use origa::domain::StudyCard;
use serde_json::{Value, json};
use ulid::Ulid;

use super::analytics::{
    level_coverage, level_coverage_words, levels_up_to, parse_level, weak_cards,
};
use super::sets::question_type;
use super::{invalid, not_found};

pub async fn create_mock_test(
    app: &crate::http::AppState,
    caller: &super::super::Caller,
    arguments: &Value,
) -> ToolResult {
    let target = parse_level(arguments)?;
    let size = arguments
        .get("size")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 40))
        .unwrap_or(20);
    let snapshot = app
        .learning
        .read(&caller.subject)
        .await
        .map_err(map_learning)?;
    let lang = *snapshot.user.native_language();
    let user = &snapshot.user;
    let weak_refs: Vec<&StudyCard> = weak_cards(user).into_iter().collect();
    // Cards of the level the user already has but has not learned: the
    // body of a mock test for an account that just imported a set.
    let level_keys: std::collections::HashSet<String> = levels_up_to(target)
        .into_iter()
        .flat_map(level_coverage_words)
        .collect();
    let level_refs: Vec<&StudyCard> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| {
            level_keys.contains(&card.card().content_key()) && !card.memory().is_known_card()
        })
        .collect();
    let mut to_load: Vec<&StudyCard> = weak_refs.clone();
    to_load.extend(level_refs.iter().copied());
    dictionary::ensure_chunks(&app.dictionary_source, &to_load).await;
    // Every item names how the question is asked and where it came from
    // (task #3582 slice 8); the full projection stays server-side in the
    // audit detail, the response below strips the answer fields.
    let tag = |mut value: Value, card: &StudyCard, source: &str| {
        value["question_type"] = json!(question_type(card.card()));
        value["source"] = json!(source);
        value
    };
    let mut items: Vec<Value> = weak_refs
        .into_iter()
        .map(|card| tag(card_json(card, &lang), card, "weak"))
        .collect();
    let mut level_cards: Vec<Value> = level_refs
        .into_iter()
        .map(|card| tag(card_json(card, &lang), card, "level_gap_card"))
        .collect();
    level_cards.truncate(size.saturating_sub(items.len()));
    items.extend(level_cards);
    if items.len() < size {
        for word in level_coverage(user, target).2 {
            if items.len() >= size {
                break;
            }
            // A gap word is not a card yet: shown, never rated.
            items.push(json!({
                "id": Value::Null, "kind": "vocabulary", "front": word, "status": "gap",
                "question_type": "recall_translation", "source": "gap_word",
            }));
        }
    }
    items.truncate(size);
    let rated_ids: Vec<String> = items
        .iter()
        .filter_map(|item| item["id"].as_str().map(str::to_string))
        .collect();
    if rated_ids.is_empty() {
        return Err(not_found(
            "no cards to test: the user has no weak cards and the level has no gaps with cards",
        ));
    }
    let test_id = Ulid::new().to_string();
    // The test lives in the audit log under the subject and the client;
    // submit_mock_test accepts only ids it finds there, and rates only the
    // cards of that test.
    let client = db_client(app).await?;
    client
        .execute(
            "DELETE FROM audit_log WHERE event = 'mock_test' AND at < now() - interval '30 days'",
            &[],
        )
        .await
        .map_err(|e| {
            ToolError::new(
                "upstream_unavailable",
                format!("audit cleanup failed: {e}"),
                true,
            )
        })?;
    let detail = json!({ "test_id": test_id, "rated_ids": rated_ids, "items": items });
    client
        .execute(
            "INSERT INTO audit_log (at, trailbase_id, client_id, event, detail)
             VALUES (now(), $1, $2, 'mock_test', $3)",
            &[
                &caller.subject.to_string(),
                &caller.client_id.to_string(),
                &detail,
            ],
        )
        .await
        .map_err(|e| {
            ToolError::new(
                "upstream_unavailable",
                format!("audit insert failed: {e}"),
                true,
            )
        })?;
    // The response carries questions only (task #3582 slice 8): every
    // field that would reveal the answer is stripped here, while the
    // audit detail above keeps the full items server-side.
    let response_items: Vec<Value> = items
        .iter()
        .map(|item| {
            let mut item = item.clone();
            if let Some(object) = item.as_object_mut() {
                for field in [
                    "back",
                    "answers",
                    "description",
                    "on_readings",
                    "kun_readings",
                    "readings",
                    "examples",
                ] {
                    object.remove(field);
                }
            }
            item
        })
        .collect();
    Ok(ok(
        json!({ "test_id": test_id, "target": format!("{target:?}"), "items": response_items, "rated_ids": rated_ids }),
        &snapshot.snapshot_at,
    ))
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

pub async fn submit_mock_test(
    app: &crate::http::AppState,
    caller: &super::super::Caller,
    arguments: &Value,
) -> ToolResult {
    let test_id = arguments
        .get("test_id")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("test_id is required (from create_mock_test)"))?
        .to_string();
    let answers = arguments
        .get("answers")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("answers array is required"))?
        .clone();
    let client = db_client(app).await?;
    // Only ids of this subject's tests are accepted, and each test once.
    let row = client
        .query_opt(
            "UPDATE audit_log SET detail = detail || '{\"submitted\": true}'::jsonb
             WHERE event = 'mock_test' AND trailbase_id = $1 AND detail ->> 'test_id' = $2
               AND NOT (detail ? 'submitted')
             RETURNING detail",
            &[&caller.subject.to_string(), &test_id],
        )
        .await
        .map_err(|e| {
            ToolError::new(
                "upstream_unavailable",
                format!("audit update failed: {e}"),
                true,
            )
        })?;
    let Some(row) = row else {
        let known = client
            .query_opt(
                "SELECT detail ? 'submitted' FROM audit_log
                 WHERE event = 'mock_test' AND trailbase_id = $1 AND detail ->> 'test_id' = $2",
                &[&caller.subject.to_string(), &test_id],
            )
            .await
            .map_err(|e| {
                ToolError::new(
                    "upstream_unavailable",
                    format!("audit read failed: {e}"),
                    true,
                )
            })?;
        return match known {
            None => Err(not_found("test_id is not a mock test of this user")),
            Some(_) => Err(ToolError::new(
                "already_submitted",
                "this mock test was already submitted; create a new one",
                false,
            )),
        };
    };
    let detail: Value =
        serde_json::from_value(row.get::<_, serde_json::Value>(0)).unwrap_or(Value::Null);
    let rated: Vec<String> = detail["rated_ids"]
        .as_array()
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let foreign: Vec<&str> = answers
        .iter()
        .filter_map(|answer| answer.get("id").and_then(Value::as_str))
        .filter(|id| !rated.iter().any(|known| known == id))
        .collect();
    if !foreign.is_empty() {
        release_test(&client, &caller.subject, &test_id).await;
        return Err(invalid(format!(
            "answers carry ids outside the test: {}",
            foreign.join(", ")
        )));
    }
    let answers_for_update = answers.clone();
    let written = app
        .learning
        .update(&caller.subject, move |user| {
            let mut rated = 0usize;
            for answer in &answers_for_update {
                let Some(id) = answer.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let Ok(card_id) = id.parse() else {
                    continue;
                };
                let correct = answer
                    .get("correct")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let rating = if correct {
                    origa::domain::Rating::Good
                } else {
                    origa::domain::Rating::Again
                };
                if user
                    .rate_card(
                        card_id,
                        rating,
                        origa::domain::RateMode::StandardLesson,
                        origa::domain::RatingContext::Explicit,
                    )
                    .is_ok()
                {
                    rated += 1;
                }
            }
            Ok::<_, origa::domain::OrigaError>(rated)
        })
        .await;
    // A failed write must not spend the test: the mark goes away and
    // the caller can submit again.
    let rated_count = match written {
        Ok(count) => count,
        Err(error) => {
            release_test(&client, &caller.subject, &test_id).await;
            return Err(map_learning(error));
        },
    };
    let total = answers.len();
    let correct = answers
        .iter()
        .filter(|a| a.get("correct").and_then(Value::as_bool) == Some(true))
        .count();
    let snapshot = app
        .learning
        .read(&caller.subject)
        .await
        .map_err(map_learning)?;
    Ok(ok(
        json!({
            "test_id": test_id,
            "score_pct": if total == 0 { 0.0 } else { correct as f64 * 100.0 / total as f64 },
            "total": total,
            "correct": correct,
            "rated_cards": rated_count,
            "written_to_stats": true,
        }),
        &snapshot.snapshot_at,
    ))
}
