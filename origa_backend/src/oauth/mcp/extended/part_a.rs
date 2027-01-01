//! Part of `extended.rs`, extracted without behavior change (uwuwu#3493).

use super::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports)]
mod part_b;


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
