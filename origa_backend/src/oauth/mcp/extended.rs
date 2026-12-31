//! Extended MCP tools for origa#3165: content checks, material intake,
//! analytics and mock tests. Implementations stay on existing domain
//! functions (`score_content`, dictionary constructors, JLPT content);
//! this module only adapts them to tool arguments.

use super::tools::{err_pub, map_learning_pub};
use crate::dictionary;
use crate::learning::LearningStore;
use origa::domain::StudyCard;
use origa::domain::{
    Card, JapaneseLevel, User, VocabularyCard, loaded_jlpt_content, score_content, tokenize_text,
};
use serde_json::{Value, json};

pub type ToolResult = Result<Value, (i32, String)>;

pub fn ok(data: Value, snapshot_at: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": data.to_string() }],
        "structuredContent": { "ok": true, "data": data, "snapshot_at": snapshot_at }
    })
}

pub fn card_json(card: &StudyCard) -> Value {
    json!({
        "id": card.card_id().to_string(),
        "kind": super::tools::card_kind(card.card()),
        "content_key": card.card().content_key(),
        "is_new": card.is_new(),
        "due": card.memory().is_due(),
        "lapses": card.memory().lapses(),
        "reps": card.memory().reps(),
    })
}

/// Adds dictionary words the user does not have yet. Returns (created, skipped).
pub fn add_words(user: &mut User, words: &[String]) -> (Vec<Value>, Vec<Value>) {
    let lang = *user.native_language();
    let mut created = Vec::new();
    let mut skipped = Vec::new();
    for word in words {
        if user.knowledge_set().vocabulary_card_by_word(word).is_some() {
            skipped.push(json!({ "word": word, "reason": "duplicate" }));
            continue;
        }
        match VocabularyCard::from_known_word(word, &lang) {
            Ok(card) => match user.create_card(Card::Vocabulary(card)) {
                Ok(study) => created.push(card_json(&study)),
                Err(e) => skipped.push(json!({ "word": word, "reason": e.to_string() })),
            },
            Err(_) => skipped.push(json!({ "word": word, "reason": "not_in_dictionary" })),
        }
    }
    (created, skipped)
}

pub fn words_from_list(value: &Value) -> Vec<String> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            item.as_str()
                .map(str::to_string)
                .or_else(|| item.get("word").and_then(Value::as_str).map(str::to_string))
                .or_else(|| {
                    item.get("surface")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
        })
        .collect()
}

fn coverage(user: &User, text: &str) -> ToolResult {
    let scored = score_content(text, user.knowledge_set().study_cards()).map_err(|e| {
        err_pub(
            "invalid_argument",
            &format!("text does not tokenize: {e}"),
            false,
        )
    })?;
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

pub async fn check_text_coverage(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let text = arguments
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| err_pub("invalid_argument", "text is required", false))?;
    if text.chars().count() > 4000 {
        return Err(err_pub(
            "invalid_argument",
            "text is longer than 4000 characters",
            false,
        ));
    }
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let data = coverage(&snapshot.user, text)?;
    Ok(ok(data, &snapshot.snapshot_at))
}

pub async fn mine_text(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let text = arguments
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| err_pub("invalid_argument", "text is required", false))?;
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let scored = score_content(text, snapshot.user.knowledge_set().study_cards()).map_err(|e| {
        err_pub(
            "invalid_argument",
            &format!("text does not tokenize: {e}"),
            false,
        )
    })?;
    let lang = *snapshot.user.native_language();
    let proposals: Vec<Value> = scored
        .unknown_words()
        .iter()
        .map(|word| {
            json!({
                "word": word,
                "in_dictionary": VocabularyCard::from_known_word(word, &lang).is_ok(),
                "card_proposal": { "kind": "vocabulary", "word": word },
            })
        })
        .collect();
    Ok(ok(
        json!({ "proposals": proposals, "unknown_kanji": scored.unknown_kanji() }),
        &snapshot.snapshot_at,
    ))
}

pub async fn check_writing(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let text = arguments
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| err_pub("invalid_argument", "text is required", false))?;
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let data = coverage(&snapshot.user, text)?;
    let corrections: Vec<Value> = data["unknown_words"]
        .as_array()
        .expect("array")
        .iter()
        .map(|word| {
            json!({
                "word": word,
                "issue": "unknown_word",
                "card_proposal": { "kind": "vocabulary", "word": word },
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

pub async fn add_material(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let words = words_from_list(arguments.get("items").unwrap_or(&Value::Null));
    intake(store, subject, words).await
}

pub async fn commit_cards(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let words = words_from_list(arguments.get("cards").unwrap_or(&Value::Null));
    intake(store, subject, words).await
}

async fn intake(store: &LearningStore, subject: &str, words: Vec<String>) -> ToolResult {
    if words.len() > 50 {
        return Err(err_pub(
            "invalid_argument",
            "at most 50 items per call",
            false,
        ));
    }
    let (created, skipped) = store
        .update(subject, move |user| {
            let (created, skipped) = add_words(user, &words);
            Ok::<_, origa::domain::OrigaError>((created, skipped))
        })
        .await
        .map_err(map_learning_pub)?;
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    Ok(ok(
        json!({ "created": created, "skipped": skipped }),
        &snapshot.snapshot_at,
    ))
}

pub async fn import_set(
    app: &crate::http::AppState,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let set_id = arguments
        .get("set_id")
        .and_then(Value::as_str)
        .ok_or_else(|| err_pub("invalid_argument", "set_id is required", false))?
        .to_string();
    let words = match dictionary::set_words(&set_id) {
        Some(words) => words,
        None => {
            let path = origa::domain::resolve_set_path(&set_id);
            let bytes = app
                .dictionary_source
                .fetch_bytes(&path)
                .await
                .map_err(|e| err_pub("not_found", &format!("set not found: {e}"), false))?;
            parse_set_words(&bytes)?
        },
    };
    let total = words.len();
    let (created, skipped) = app
        .learning
        .update(subject, move |user| {
            let (created, skipped) = add_words(user, &words);
            user.mark_set_as_imported(set_id.clone());
            Ok::<_, origa::domain::OrigaError>((created, skipped))
        })
        .await
        .map_err(map_learning_pub)?;
    let snapshot = app.learning.read(subject).await.map_err(map_learning_pub)?;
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
    let wanted = words_from_list(arguments.get("words").unwrap_or(&Value::Null));
    let in_set = dictionary::set_words(&set_id);
    let words: Vec<String> = match &in_set {
        Some(set_words) => wanted
            .iter()
            .filter(|w| set_words.contains(w))
            .cloned()
            .collect(),
        None => wanted.clone(),
    };
    let missing: Vec<String> = wanted
        .iter()
        .filter(|w| !words.contains(w))
        .cloned()
        .collect();
    let (created, skipped) = app
        .learning
        .update(subject, move |user| {
            let (created, skipped) = add_words(user, &words);
            if !set_id.is_empty() {
                user.mark_set_as_imported(set_id.clone());
            }
            Ok::<_, origa::domain::OrigaError>((created, skipped))
        })
        .await
        .map_err(map_learning_pub)?;
    let snapshot = app.learning.read(subject).await.map_err(map_learning_pub)?;
    Ok(ok(
        json!({ "created": created, "skipped": skipped, "missing_in_set": missing }),
        &snapshot.snapshot_at,
    ))
}

fn parse_set_words(bytes: &[u8]) -> Result<Vec<String>, (i32, String)> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|e| err_pub("not_found", &format!("set does not parse: {e}"), false))?;
    let words = value
        .get("words")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.as_str()
                        .map(str::to_string)
                        .or_else(|| item.get("word").and_then(Value::as_str).map(str::to_string))
                        .or_else(|| {
                            item.get("surface")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                        })
                })
                .collect::<Vec<String>>()
        })
        .unwrap_or_default();
    Ok(words)
}

pub async fn list_sets(app: &crate::http::AppState, subject: &str) -> ToolResult {
    let snapshot = app.learning.read(subject).await.map_err(map_learning_pub)?;
    let imported = snapshot.user.imported_sets();
    let sets: Vec<Value> = dictionary::loaded_sets()
        .into_iter()
        .map(|(set_id, size)| json!({ "set_id": set_id, "size": size, "imported": imported.contains(&set_id) }))
        .collect();
    Ok(ok(json!({ "sets": sets }), &snapshot.snapshot_at))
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

pub async fn insights(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let _ = arguments;
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let user = &snapshot.user;
    let mut by_kind: std::collections::HashMap<&'static str, (usize, u32, u32)> =
        Default::default();
    for card in user.knowledge_set().study_cards().values() {
        let entry = by_kind
            .entry(super::tools::card_kind(card.card()))
            .or_default();
        entry.0 += 1;
        entry.1 += card.memory().reps();
        entry.2 += card.memory().lapses();
    }
    let accuracy: Vec<Value> = by_kind
        .iter()
        .map(|(kind, (count, reps, lapses))| {
            json!({
                "kind": kind, "cards": count, "reps": reps, "lapses": lapses,
                "retention": if reps + lapses == 0 { 1.0 } else { *reps as f64 / (reps + lapses) as f64 },
            })
        })
        .collect();
    let weak: Vec<Value> = weak_cards(user)
        .into_iter()
        .take(20)
        .map(|card| {
            json!({
                "id": card.card_id().to_string(),
                "kind": super::tools::card_kind(card.card()),
                "content_key": card.card().content_key(),
                "lapses": card.memory().lapses(),
                "reps": card.memory().reps(),
                "reason": "repeated lapses",
            })
        })
        .collect();
    Ok(ok(
        json!({ "accuracy": accuracy, "weak_cards": weak }),
        &snapshot.snapshot_at,
    ))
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
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let user = &snapshot.user;
    let mut groups: std::collections::HashMap<String, (usize, u32, Vec<Value>)> =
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
            _ => super::tools::card_kind(card.card()).to_string(),
        };
        let entry = groups.entry(key).or_default();
        entry.0 += 1;
        entry.1 += card.memory().lapses();
        if entry.2.len() < 3 {
            entry.2.push(json!({ "id": card.card_id().to_string(), "content_key": card.card().content_key() }));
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

fn parse_level(arguments: &Value) -> Result<JapaneseLevel, (i32, String)> {
    let raw = arguments
        .get("target_jlpt")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            err_pub(
                "invalid_argument",
                "target_jlpt is required (N5..N1)",
                false,
            )
        })?;
    raw.parse::<JapaneseLevel>()
        .map_err(|_| err_pub("invalid_argument", "target_jlpt must be N5..N1", false))
}

fn levels_up_to(target: JapaneseLevel) -> Vec<JapaneseLevel> {
    JapaneseLevel::ALL
        .iter()
        .copied()
        .take_while(|level| *level != target)
        .chain(std::iter::once(target))
        .collect()
}

fn level_coverage(user: &User, level: JapaneseLevel) -> (usize, usize, Vec<String>) {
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

pub async fn readiness_forecast(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let target = parse_level(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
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

pub async fn load_plan(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let target = parse_level(arguments)?;
    let minutes = arguments
        .get("minutes_per_day")
        .and_then(Value::as_u64)
        .ok_or_else(|| err_pub("invalid_argument", "minutes_per_day is required", false))?
        as usize;
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let user = &snapshot.user;
    let remaining: usize = levels_up_to(target)
        .iter()
        .map(|level| {
            let (known, total, _) = level_coverage(user, *level);
            total - known
        })
        .sum();
    let per_day = (minutes / 2).max(1);
    let days = remaining.div_ceil(per_day);
    Ok(ok(
        json!({
            "target": format!("{target:?}"),
            "remaining_words": remaining,
            "daily_new_cards": per_day,
            "days_required": days,
            "assumption": "2 minutes per new card",
        }),
        &snapshot.snapshot_at,
    ))
}

pub async fn create_mock_test(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let target = parse_level(arguments)?;
    let size = arguments
        .get("size")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 40))
        .unwrap_or(20);
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let user = &snapshot.user;
    let mut items: Vec<Value> = weak_cards(user)
        .into_iter()
        .map(|card| {
            json!({
                "id": card.card_id().to_string(),
                "kind": super::tools::card_kind(card.card()),
                "prompt": card.card().content_key(),
            })
        })
        .collect();
    if items.len() < size {
        let gaps = level_coverage(user, target).2;
        for word in gaps {
            if items.len() >= size {
                break;
            }
            items.push(json!({ "id": null, "kind": "vocabulary", "prompt": word }));
        }
    }
    items.truncate(size);
    Ok(ok(
        json!({ "target": format!("{target:?}"), "items": items }),
        &snapshot.snapshot_at,
    ))
}

pub async fn submit_mock_test(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let answers = arguments
        .get("answers")
        .and_then(Value::as_array)
        .ok_or_else(|| err_pub("invalid_argument", "answers array is required", false))?
        .clone();
    let answers_for_update = answers.clone();
    let rated = store
        .update(subject, move |user| {
            let mut rated = Vec::new();
            for answer in &answers_for_update {
                let Some(id) = answer.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let Ok(card_id) = id.parse() else { continue };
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
                    rated.push(id.to_string());
                }
            }
            Ok::<_, origa::domain::OrigaError>(rated)
        })
        .await
        .map_err(map_learning_pub)?;
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let total = answers.len();
    let correct = answers
        .iter()
        .filter(|a| a.get("correct").and_then(Value::as_bool) == Some(true))
        .count();
    Ok(ok(
        json!({
            "score_pct": if total == 0 { 0.0 } else { correct as f64 * 100.0 / total as f64 },
            "total": total,
            "correct": correct,
            "rated_cards": rated,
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
    let snapshot = store.read(subject).await.map_err(map_learning_pub)?;
    let user = &snapshot.user;
    let items: Vec<Value> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| {
            let key = card.card().content_key();
            keywords.iter().any(|kw| key.contains(kw))
                || arguments
                    .get("custom_text")
                    .and_then(Value::as_str)
                    .is_some_and(|text| text.contains(&key))
        })
        .map(|card| {
            json!({
                "id": card.card_id().to_string(),
                "kind": super::tools::card_kind(card.card()),
                "content_key": card.card().content_key(),
                "known": card.memory().is_known_card(),
            })
        })
        .collect();
    Ok(ok(
        json!({ "situation": situation, "items": items }),
        &snapshot.snapshot_at,
    ))
}
