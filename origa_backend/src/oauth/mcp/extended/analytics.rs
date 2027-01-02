//! Learner analytics: insights, error breakdown, level readiness
//! forecast and the load plan over the learning store.

use super::super::tools::{ToolError, ToolResult, card_json, card_kind, map_learning, ok};
use crate::dictionary;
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

pub async fn insights(
    store: &LearningStore,
    source: &dictionary::Source,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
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
    let weak_refs: Vec<&StudyCard> = weak_cards(user).into_iter().take(20).collect();
    dictionary::ensure_chunks(source, &weak_refs).await;
    let weak: Vec<Value> = weak_refs
        .into_iter()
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
    source: &dictionary::Source,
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
    let mut groups: std::collections::BTreeMap<String, (usize, u32, Vec<&StudyCard>)> =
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
            entry.2.push(card);
        }
    }
    let example_refs: Vec<&StudyCard> = groups
        .values()
        .flat_map(|(_, _, examples)| examples.iter().copied())
        .collect();
    dictionary::ensure_chunks(source, &example_refs).await;
    let groups: std::collections::BTreeMap<String, (usize, u32, Vec<Value>)> = groups
        .into_iter()
        .map(|(key, (count, lapses, examples))| {
            (
                key,
                (
                    count,
                    lapses,
                    examples.iter().map(|card| card_json(card, &lang)).collect(),
                ),
            )
        })
        .collect();
    let total: usize = groups.values().map(|(count, ..)| *count).sum();
    let lapses_total: u32 = groups.values().map(|(_, lapses, _)| *lapses).sum();
    let share = |part: f64, whole: f64| if whole == 0.0 { 0.0 } else { part / whole };
    let out: Vec<Value> = groups
        .into_iter()
        .map(|(key, (count, lapses, examples))| {
            json!({
                "key": key, "count": count, "lapses": lapses,
                // Two named shares replace the old ambiguous `share`
                // (task #3582 slice 4, breaking): of cards and of lapses.
                "cards_share": share(count as f64, total as f64),
                "lapses_share": share(lapses as f64, lapses_total as f64),
                "examples": examples,
            })
        })
        .collect();
    Ok(ok(
        json!({ "group_by": group_by, "groups": out, "lapses_total": lapses_total }),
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
        } else {
            // All gaps; callers page them with an explicit total instead
            // of a silent cap (task #3582 slice 5).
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

/// Minutes per day behind each daily load: the upper bounds of the
/// `load_for_minutes` bands in `tools.rs` (Maximum has no upper bound;
/// 90 is the accepted value). The forecast projects at the minutes of
/// the user's current load so forecast and load plan share one formula.
pub(super) fn minutes_for_load(load: origa::domain::DailyLoad) -> u64 {
    use origa::domain::DailyLoad;
    match load {
        DailyLoad::Minimal => 10,
        DailyLoad::Light => 20,
        DailyLoad::Medium => 35,
        DailyLoad::Hard => 50,
        DailyLoad::Heavy => 70,
        DailyLoad::Maximum => 90,
    }
}

/// New cards per day and total days for `remaining` words at `minutes`
/// per day, at 2 minutes per new card. The single day formula behind
/// `get_readiness_forecast` and `get_load_plan`.
pub(super) fn days_for_minutes(remaining: usize, minutes: u64) -> (usize, usize) {
    let per_day = ((minutes / 2) as usize).max(1);
    (per_day, remaining.div_ceil(per_day))
}

pub async fn readiness_forecast(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let target = parse_level(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let user = &snapshot.user;
    let gaps_offset = arguments
        .get("gaps_cursor")
        .and_then(Value::as_str)
        .and_then(|c| c.parse::<usize>().ok())
        .unwrap_or(0);
    let mut coverage = Vec::new();
    let mut remaining = 0usize;
    for level in levels_up_to(target) {
        let (known, total, gaps) = level_coverage(user, level);
        remaining += total - known;
        let gaps_total = gaps.len();
        let gaps_page: Vec<String> = gaps.into_iter().skip(gaps_offset).take(20).collect();
        coverage.push(json!({
            "level": format!("{level:?}"), "known": known, "total": total,
            "pct": if total == 0 { 100.0 } else { known as f64 * 100.0 / total as f64 },
            "gaps_total": gaps_total,
            "gaps": gaps_page,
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
    // One day formula with the load plan (task #3582 slice 5): the
    // projection runs at the minutes of the user's current daily load,
    // not at the recent review pace (kept informational only).
    let assumed_minutes = minutes_for_load(*user.daily_load());
    let (_, days_required) = days_for_minutes(remaining, assumed_minutes);
    let projected_ready_date = (chrono::Utc::now().date_naive()
        + chrono::Duration::days(days_required as i64))
    .to_string();
    Ok(ok(
        json!({
            "target": format!("{target:?}"),
            "coverage": coverage,
            "remaining_words": remaining,
            "reviews_per_day_recent": (pace_per_day * 10.0).round() / 10.0,
            "assumed_minutes_per_day": assumed_minutes,
            "days_required": days_required,
            "basis": "2 minutes per new card at the current daily load",
            "projected_ready_date": projected_ready_date,
            "day_boundary": "utc",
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
    let (per_day, days) = days_for_minutes(remaining, minutes as u64);
    Ok(ok(
        json!({
            "target": format!("{target:?}"),
            "remaining_words": remaining,
            "daily_new_cards": per_day,
            "days_required": days,
            "assumption": "2 minutes per new card",
            "day_boundary": "utc",
        }),
        &snapshot.snapshot_at,
    ))
}
