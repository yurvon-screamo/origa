//! Material intake tools: coverage/mine checks over user text and
//! adding mined cards (`add_material` stages, `commit_cards` saves).

use super::super::tools::{ToolError, ToolResult, card_json, map_learning, ok};
use crate::learning::LearningStore;
use origa::domain::{
    Card, CounterCard, GrammarRuleCard, KanjiCard, NativeLanguage, User, VocabularyCard,
    score_content, tokenize_text,
};
use serde_json::{Value, json};
use ulid::Ulid;

use super::{MAX_ITEMS, invalid, text_argument};

/// One material item: what the bot asked to add.
pub(super) struct MaterialItem {
    pub(super) kind: String,
    pub(super) surface: String,
    pub(super) grammar_rule_id: String,
}

pub(super) fn material_items(value: &Value, key: &str) -> Result<Vec<MaterialItem>, ToolError> {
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

/// Adds material the user does not have yet. Returns (created, skipped).
pub(super) fn add_items(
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

fn coverage(user: &User, text: &str) -> ToolResult {
    let scored = score_content(text, user.knowledge_set().study_cards())
        .map_err(|e| invalid(format!("text does not tokenize: {e}")))?;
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
    let text = text_argument(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let data = coverage(&snapshot.user, &text)?;
    Ok(ok(data, &snapshot.snapshot_at))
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

pub async fn check_writing(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    let text = text_argument(arguments)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let data = coverage(&snapshot.user, &text)?;
    let empty: Vec<Value> = Vec::new();
    let corrections: Vec<Value> = data["unknown_words"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(|word| {
            json!({
                "word": word,
                "issue": "unknown_word",
                "card_proposal": { "kind": "vocabulary", "surface": word },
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

async fn intake(store: &LearningStore, subject: &str, items: Vec<MaterialItem>) -> ToolResult {
    let (created, skipped) = store
        .update(subject, move |user| {
            let lang = *user.native_language();
            Ok::<_, origa::domain::OrigaError>(add_items(user, &items, &lang))
        })
        .await
        .map_err(map_learning)?;
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    Ok(ok(
        json!({ "created": created, "skipped": skipped }),
        &snapshot.snapshot_at,
    ))
}

pub async fn add_material(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    intake(store, subject, material_items(arguments, "items")?).await
}

pub async fn commit_cards(store: &LearningStore, subject: &str, arguments: &Value) -> ToolResult {
    intake(store, subject, material_items(arguments, "cards")?).await
}
