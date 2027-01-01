//! Part of `extended.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(crate) fn material_items(value: &Value, key: &str) -> Result<Vec<MaterialItem>, ToolError> {
    let items = value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| invalid(format!("{key} must be an array")))?;
    if items.len() > MAX_ITEMS {
        return Err(invalid(format!("at most {MAX_ITEMS} items per call")));
    }
    items
        .iter()
        .map(|item| {
            Ok(MaterialItem {
                kind: item
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("vocabulary")
                    .to_string(),
                surface: item
                    .get("surface")
                    .or_else(|| item.get("word"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                grammar_rule_id: item
                    .get("grammar_rule_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            })
        })
        .collect()
}
pub async fn mine_text(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let text = text_argument(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let scored = score_content(&text, snapshot.user.knowledge_set().study_cards())
        .map_err(|e| invalid(format!("text does not tokenize: {e}")))?;
    let lang = *snapshot.user.native_language();
    let (limit, offset) = super::super::tools::page(arguments);
    let proposals: Vec<Value> = scored
        .unknown_words()
        .iter()
        .map(|word| {
            json!({
                "surface": word,
                "kind": "vocabulary",
                "in_dictionary": VocabularyCard::from_known_word(word, &lang).is_ok(),
                "card_proposal": { "kind": "vocabulary", "surface": word },
            })
        })
        .chain(scored.unknown_kanji().iter().map(|kanji| {
            json!({
                "surface": kanji,
                "kind": "kanji",
                "in_dictionary": KanjiCard::new(kanji.clone()).is_ok(),
                "card_proposal": { "kind": "kanji", "surface": kanji },
            })
        }))
        .collect();
    let total = proposals.len();
    let next = super::super::tools::next_cursor(offset + limit, total);
    let proposals: Vec<Value> = proposals.into_iter().skip(offset).take(limit).collect();
    Ok(ok(
        json!({ "proposals": proposals, "total": total, "next_cursor": next }),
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
        .ok_or_else(|| invalid("set_id is required"))?
        .to_string();
    let words = set_words(app, &set_id).await?;
    let total = words.len();
    let set_for_update = set_id.clone();
    let (created, skipped) = app
        .learning
        .update(subject, move |user| {
            let lang = *user.native_language();
            let items: Vec<MaterialItem> = words
                .iter()
                .map(|word| MaterialItem {
                    kind: "vocabulary".to_string(),
                    surface: word.clone(),
                    grammar_rule_id: String::new(),
                })
                .collect();
            let (created, skipped) = add_items(user, &items, &lang);
            // The set counts as imported only when it put something in.
            if !created.is_empty() {
                user.mark_set_as_imported(set_for_update.clone());
            }
            Ok::<_, origa::domain::OrigaError>((created, skipped))
        })
        .await
        .map_err(map_learning)?;
    let snapshot = app.learning.read(subject).await.map_err(map_learning)?;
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
    let wanted = material_items(
        &json!({ "items": arguments.get("words").cloned().unwrap_or(json!([])) }),
        "items",
    )?
    .into_iter()
    .map(|item| item.surface)
    .collect::<Vec<String>>();
    let in_set = set_words(app, &set_id).await?;
    let words: Vec<String> = wanted
        .iter()
        .filter(|w| in_set.contains(w))
        .cloned()
        .collect();
    let missing: Vec<String> = wanted
        .iter()
        .filter(|w| !words.contains(w))
        .cloned()
        .collect();
    let set_for_update = set_id.clone();
    let (created, skipped) = app
        .learning
        .update(subject, move |user| {
            let lang = *user.native_language();
            let items: Vec<MaterialItem> = words
                .iter()
                .map(|word| MaterialItem {
                    kind: "vocabulary".to_string(),
                    surface: word.clone(),
                    grammar_rule_id: String::new(),
                })
                .collect();
            let (created, skipped) = add_items(user, &items, &lang);
            if !created.is_empty() {
                user.mark_set_as_imported(set_for_update.clone());
            }
            Ok::<_, origa::domain::OrigaError>((created, skipped))
        })
        .await
        .map_err(map_learning)?;
    let snapshot = app.learning.read(subject).await.map_err(map_learning)?;
    Ok(ok(
        json!({ "created": created, "skipped": skipped, "missing_in_set": missing }),
        &snapshot.snapshot_at,
    ))
}
pub(crate) fn set_title(set_id: &str, lang: &NativeLanguage) -> String {
    let level = set_id
        .strip_prefix("jlpt_")
        .map(|rest| rest.to_uppercase())
        .unwrap_or_else(|| set_id.to_uppercase());
    let name = match lang {
        NativeLanguage::Russian => "рекомендуемые слова",
        NativeLanguage::Korean => "추천 단어",
        NativeLanguage::Vietnamese => "từ vựng khuyến nghị",
        _ => "recommended words",
    };
    format!("{level}: {name}")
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
