//! Part of `extended.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Adds material the user does not have yet. Returns (created, skipped).
pub(crate) fn add_items(
    user: &mut User,
    items: &[MaterialItem],
    lang: &NativeLanguage,
) -> (Vec<Value>, Vec<Value>) {
    let mut created = Vec::new();
    let mut skipped = Vec::new();
    for item in items {
        let surface = item.surface.trim().to_string();
        if surface.is_empty() && item.kind != "grammar" {
            skipped.push(
                json!({ "kind": item.kind, "surface": item.surface, "reason": "empty surface" }),
            );
            continue;
        }
        let existing = user.knowledge_set().study_cards().values().any(|card| {
            card.card().content_key() == surface
                || card.card().content_key() == item.grammar_rule_id
        });
        if existing {
            skipped
                .push(json!({ "kind": item.kind, "surface": item.surface, "reason": "duplicate" }));
            continue;
        }
        // A grammar item goes through the domain constructor first, the
        // single place that knows whether a rule exists; its refusal is
        // reported by value, not read off an error text.
        if item.kind == "grammar" {
            let known = item
                .grammar_rule_id
                .parse::<Ulid>()
                .ok()
                .is_some_and(|id| GrammarRuleCard::new(id).is_ok());
            if !known {
                skipped.push(json!({
                    "kind": item.kind, "surface": item.surface,
                    "grammar_rule_id": item.grammar_rule_id, "reason": "invalid_grammar_rule_id"
                }));
                continue;
            }
        }
        let card = match item.kind.as_str() {
            "vocabulary" => VocabularyCard::from_known_word(&surface, lang).map(Card::Vocabulary),
            "kanji" => KanjiCard::new(surface.clone()).map(Card::Kanji),
            "counter" => Ok(Card::Counter(CounterCard::new(surface.clone()))),
            "grammar" => item
                .grammar_rule_id
                .parse::<Ulid>()
                .map_err(|_| origa::domain::OrigaError::RepositoryError {
                    reason: "grammar_rule_id is not a rule ULID".to_string(),
                })
                .and_then(GrammarRuleCard::new)
                .map(Card::Grammar),
            other => Err(origa::domain::OrigaError::RepositoryError {
                reason: format!("unknown kind: {other}"),
            }),
        };
        match card {
            Ok(card) => match user.create_card(card) {
                Ok(study) => created.push(card_json(&study, lang)),
                Err(e) => skipped.push(
                    json!({ "kind": item.kind, "surface": item.surface, "reason": e.to_string() }),
                ),
            },
            Err(_) => skipped.push(json!({
                "kind": item.kind, "surface": item.surface, "reason": "not_in_dictionary"
            })),
        }
    }
    (created, skipped)
}
pub async fn error_breakdown(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let group_by = arguments
        .get("group_by")
        .and_then(Value::as_str)
        .unwrap_or("card_kind");
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let lang = *snapshot.user.native_language();
    let user = &snapshot.user;
    let mut groups: std::collections::BTreeMap<String, (usize, u32, Vec<Value>)> =
        Default::default();
    for card in user.knowledge_set().study_cards().values() {
        let key = match group_by {
            "reason" => if card.memory().lapses() >= 3 {
                "leech"
            } else if card.memory().reps() <= 2 {
                "young"
            } else {
                "mature"
            }
            .to_string(),
            _ => card_kind(card.card()).to_string(),
        };
        let entry = groups.entry(key).or_default();
        entry.0 += 1;
        entry.1 += card.memory().lapses();
        if entry.2.len() < 3 {
            entry.2.push(card_json(card, &lang));
        }
    }
    let total: usize = groups.values().map(|(count, ..)| *count).sum();
    let out: Vec<Value> = groups
        .into_iter()
        .map(|(key, (count, lapses, examples))| {
            json!({
                "key": key, "count": count, "lapses": lapses,
                "share": if total == 0 { 0.0 } else { count as f64 / total as f64 },
                "examples": examples,
            })
        })
        .collect();
    Ok(ok(
        json!({ "group_by": group_by, "groups": out }),
        &snapshot.snapshot_at,
    ))
}
pub async fn readiness_forecast(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let target = parse_level(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let user = &snapshot.user;
    let mut coverage = Vec::new();
    let mut remaining = 0usize;
    for level in levels_up_to(target) {
        let (known, total, gaps) = level_coverage(user, level);
        remaining += total - known;
        coverage.push(json!({
            "level": format!("{level:?}"), "known": known, "total": total,
            "pct": if total == 0 { 100.0 } else { known as f64 * 100.0 / total as f64 },
            "gaps": gaps,
        }));
    }
    let history = user.knowledge_set().lesson_history();
    let recent_reviews: usize = history
        .iter()
        .rev()
        .take(7)
        .map(|item| item.total_ratings())
        .sum();
    let pace_per_day = recent_reviews as f64 / 7.0;
    let projected_ready_date = if pace_per_day > 0.0 && remaining > 0 {
        let days = (remaining as f64 / pace_per_day).ceil() as i64;
        Some(
            (chrono::Utc::now() + chrono::Duration::days(days))
                .date_naive()
                .to_string(),
        )
    } else {
        None
    };
    Ok(ok(
        json!({
            "target": format!("{target:?}"),
            "coverage": coverage,
            "remaining_words": remaining,
            "reviews_per_day_recent": (pace_per_day * 10.0).round() / 10.0,
            "projected_ready_date": projected_ready_date,
        }),
        &snapshot.snapshot_at,
    ))
}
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
    let mut items: Vec<Value> = weak_cards(user)
        .into_iter()
        .map(|card| card_json(card, &lang))
        .collect();
    // Cards of the level the user already has but has not learned: the
    // body of a mock test for an account that just imported a set.
    let level_keys: std::collections::HashSet<String> = levels_up_to(target)
        .into_iter()
        .flat_map(level_coverage_words)
        .collect();
    let mut level_cards: Vec<Value> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| {
            level_keys.contains(&card.card().content_key()) && !card.memory().is_known_card()
        })
        .map(|card| card_json(card, &lang))
        .collect();
    level_cards.truncate(size.saturating_sub(items.len()));
    items.extend(level_cards);
    if items.len() < size {
        for word in level_coverage(user, target).2 {
            if items.len() >= size {
                break;
            }
            // A gap word is not a card yet: shown, never rated.
            items.push(
                json!({ "id": Value::Null, "kind": "vocabulary", "front": word, "status": "gap" }),
            );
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
    Ok(ok(
        json!({ "test_id": test_id, "target": format!("{target:?}"), "items": items, "rated_ids": rated_ids }),
        &snapshot.snapshot_at,
    ))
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
