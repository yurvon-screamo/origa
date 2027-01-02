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
    // Words and kanji never share a percentage (task #3582 slice 6): the
    // word coverage counts distinct word forms, the kanji coverage the
    // distinct kanji characters, each with its named denominator.
    let word_total = scored.known_words().len() + scored.unknown_words().len();
    let kanji_total = scored.known_kanji().len() + scored.unknown_kanji().len();
    let pct = |known: usize, total: usize| {
        let value = if total == 0 {
            100.0
        } else {
            known as f64 * 100.0 / total as f64
        };
        (value * 10.0).round() / 10.0
    };
    let tokens_total = tokenize_text(text).map(|tokens| tokens.len()).unwrap_or(0);
    Ok(json!({
        "coverage_pct": pct(scored.known_words().len(), word_total),
        "word_tokens_total": word_total,
        "known_words": scored.known_words(),
        "unknown_words": scored.unknown_words(),
        "kanji_coverage_pct": pct(scored.known_kanji().len(), kanji_total),
        "distinct_kanji_total": kanji_total,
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
    let tokens =
        tokenize_text(&text).map_err(|e| invalid(format!("text does not tokenize: {e}")))?;
    let lang = *snapshot.user.native_language();
    let include_proper = arguments
        .get("include_proper_nouns")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // Occurrences and parts of speech per base form, from the same
    // tokenization `score_content` classified (task #3582 slice 6).
    let mut stats: std::collections::BTreeMap<String, (usize, bool)> = Default::default();
    for token in &tokens {
        if !token.part_of_speech().is_vocabulary_word() {
            continue;
        }
        let entry = stats
            .entry(token.orthographic_base_form().to_string())
            .or_default();
        entry.0 += 1;
        // Any proper-noun occurrence marks the base form proper: a
        // homograph tokenized both ways is excluded conservatively.
        entry.1 |= *token.part_of_speech() == origa::domain::PartOfSpeech::ProperNoun;
    }
    let unknown: std::collections::HashSet<&str> =
        scored.unknown_words().iter().map(String::as_str).collect();
    let mut proposals: Vec<Value> = Vec::new();
    for (word, (occurrences, proper)) in &stats {
        if !unknown.contains(word.as_str()) {
            continue;
        }
        if *proper && !include_proper {
            continue;
        }
        let in_dictionary = VocabularyCard::from_known_word(word, &lang).is_ok();
        let mut proposal = json!({
            "surface": word,
            "kind": "vocabulary",
            "occurrences": occurrences,
            "in_dictionary": in_dictionary,
            "card_proposal": { "kind": "vocabulary", "surface": word },
        });
        if let Some(reading) = super::super::tools::word_reading(word) {
            proposal["reading"] = json!(reading);
        }
        if in_dictionary {
            if let Some(translations) = origa::dictionary::vocabulary::get_translations(word, &lang)
            {
                proposal["translations"] = json!(translations);
            }
        }
        proposals.push(proposal);
    }
    for kanji in scored.unknown_kanji() {
        let in_dictionary = KanjiCard::new(kanji.clone()).is_ok();
        let mut proposal = json!({
            "surface": kanji,
            "kind": "kanji",
            "occurrences": text.matches(kanji.as_str()).count(),
            "in_dictionary": in_dictionary,
            "card_proposal": { "kind": "kanji", "surface": kanji },
        });
        if let Ok(info) = origa::dictionary::kanji::get_kanji_info(kanji) {
            proposal["on_readings"] = json!(info.on_readings());
            proposal["kun_readings"] = json!(info.kun_readings());
        }
        proposals.push(proposal);
    }
    proposals.sort_by(|a, b| {
        b["occurrences"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["occurrences"].as_u64().unwrap_or(0))
            .then_with(|| {
                a["surface"]
                    .as_str()
                    .unwrap_or_default()
                    .cmp(b["surface"].as_str().unwrap_or_default())
            })
    });
    let (limit, offset) = super::super::tools::page(arguments);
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
    // Honest scope (task #3582 slice 6): only unknown words are checked,
    // never grammar; the note speaks the user's native language.
    let level_note = match snapshot.user.native_language() {
        NativeLanguage::Russian => {
            "Проверяются только незнакомые слова: каждое предлагается как карточка, отправьте их через commit_cards. Грамматика не проверяется."
        },
        NativeLanguage::Korean => {
            "모르는 단어만 검사합니다. 각 단어는 카드로 제안되며 commit_cards로 확정합니다. 문법은 검사하지 않습니다."
        },
        NativeLanguage::Vietnamese => {
            "Chỉ kiểm tra những từ chưa biết: mỗi từ được đề xuất thành thẻ, gửi qua commit_cards. Ngữ pháp không được kiểm tra."
        },
        NativeLanguage::English => {
            "Unknown words only: each is proposed as a card; commit them with commit_cards. Grammar is not checked."
        },
    };
    Ok(ok(
        json!({
            "corrections": corrections,
            "coverage_pct": data["coverage_pct"],
            "scope": "unknown_words_only",
            "level_note": level_note,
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
