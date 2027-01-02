//! Learner analytics: insights, error breakdown, level readiness
//! forecast and the load plan over the learning store.

use super::super::tools::{ToolError, ToolResult, card_json, card_kind, map_learning, ok};
use crate::learning::LearningStore;
use origa::domain::{JapaneseLevel, StudyCard, User, loaded_jlpt_content};
use serde_json::{Value, json};

use super::invalid;

pub(super) fn weak_cards(user: &User) -> Vec<&StudyCard> {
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
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let lang = *snapshot.user.native_language();
    let user = &snapshot.user;
    // The cards carry no dates, so accuracy by kind is all-time; the
    // period selects the days of the review history that are summed.
    let days_in_period: Vec<_> = user
        .knowledge_set()
        .lesson_history()
        .iter()
        .filter(|item| super::super::tools::in_period(arguments, item.timestamp().date_naive()))
        .collect();
    let mut by_kind: std::collections::BTreeMap<&'static str, (usize, u32, u32)> =
        Default::default();
    for card in user.knowledge_set().study_cards().values() {
        let entry = by_kind.entry(card_kind(card.card())).or_default();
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
            let mut value = card_json(card, &lang);
            value["reason"] = json!("repeated lapses");
            value
        })
        .collect();
    Ok(ok(
        json!({
            "accuracy": accuracy,
            "accuracy_scope": "all_time",
            "reviews_in_period": {
                "days": days_in_period.len(),
                "good": days_in_period.iter().map(|item| item.positive_ratings()).sum::<usize>(),
                "again": days_in_period.iter().map(|item| item.negative_ratings()).sum::<usize>(),
            },
            "weak_cards": weak,
        }),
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

pub(super) fn parse_level(arguments: &Value) -> Result<JapaneseLevel, ToolError> {
    let raw = arguments
        .get("target_jlpt")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("target_jlpt is required (N5..N1)"))?;
    raw.parse::<JapaneseLevel>()
        .map_err(|_| invalid("target_jlpt must be N5..N1"))
}

pub(super) fn levels_up_to(target: JapaneseLevel) -> Vec<JapaneseLevel> {
    JapaneseLevel::ALL
        .iter()
        .copied()
        .take_while(|level| *level != target)
        .chain(std::iter::once(target))
        .collect()
}

/// The words of a level as the server loaded them.
pub(super) fn level_coverage_words(level: JapaneseLevel) -> Vec<String> {
    let Some(content) = loaded_jlpt_content() else {
        return Vec::new();
    };
    content
        .words_by_level
        .get(&level)
        .map(|words| words.iter().map(|word| word.to_string()).collect())
        .unwrap_or_default()
}

pub(super) fn level_coverage(user: &User, level: JapaneseLevel) -> (usize, usize, Vec<String>) {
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

pub(super) fn remaining_to(user: &User, target: JapaneseLevel) -> usize {
    levels_up_to(target)
        .iter()
        .map(|level| {
            let (known, total, _) = level_coverage(user, *level);
            total - known
        })
        .sum()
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

pub async fn load_plan(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let target = parse_level(arguments)?;
    let minutes = arguments
        .get("minutes_per_day")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid("minutes_per_day is required"))? as usize;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let remaining = remaining_to(&snapshot.user, target);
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
