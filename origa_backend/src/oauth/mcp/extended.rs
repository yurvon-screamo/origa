//! Extended MCP tools for origa#3165: content checks, material intake,
//! analytics and mock tests. Implementations stay on existing domain
//! functions (`score_content`, dictionary constructors, JLPT content);
//! this module only adapts them to tool arguments.

use super::tools::{ToolError, ToolResult, card_json, card_kind, map_learning, ok};
use crate::dictionary;
use crate::learning::LearningStore;
use origa::domain::{
    Card, CounterCard, GrammarRuleCard, JapaneseLevel, KanjiCard, NativeLanguage, StudyCard, User,
    VocabularyCard, loaded_jlpt_content, score_content, tokenize_text,
};
use serde_json::{Value, json};
use ulid::Ulid;

const MAX_ITEMS: usize = 50;

fn invalid(message: impl Into<String>) -> ToolError {
    ToolError::new("invalid_argument", message, false)
}

fn not_found(message: impl Into<String>) -> ToolError {
    ToolError::new("not_found", message, false)
}

/// One material item: what the bot asked to add.
struct MaterialItem {
    kind: String,
    surface: String,
    grammar_rule_id: String,
}

fn material_items(value: &Value, key: &str) -> Result<Vec<MaterialItem>, ToolError> {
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
fn add_items(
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

fn text_argument(arguments: &Value) -> Result<String, ToolError> {
    let text = arguments
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("text is required"))?;
    if text.chars().count() > 4000 {
        return Err(invalid("text is longer than 4000 characters"));
    }
    Ok(text.to_string())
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
        if let Some(reading) = super::tools::word_reading(word) {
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
    let (limit, offset) = super::tools::page(arguments);
    let total = proposals.len();
    let next = super::tools::next_cursor(offset + limit, total);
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

/// The words of a well-known set: from the startup index, else from the CDN
/// file verified the same way as at startup (manifest hash + pin when pinned).
async fn set_words(app: &crate::http::AppState, set_id: &str) -> Result<Vec<String>, ToolError> {
    if let Some(words) = dictionary::set_words(set_id) {
        return Ok(words);
    }
    if set_id.contains("..") {
        return Err(not_found("set not found"));
    }
    let path = origa::domain::resolve_set_path(set_id);
    let bytes = dictionary::fetch_verified(&app.dictionary_source, &path)
        .await
        .map_err(|e| not_found(format!("set not found: {e}")))?;
    parse_set_words(&bytes)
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

fn parse_set_words(bytes: &[u8]) -> Result<Vec<String>, ToolError> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|e| not_found(format!("set does not parse: {e}")))?;
    Ok(value
        .get("words")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.as_str()
                        .map(str::to_string)
                        .or_else(|| item.get("word").and_then(Value::as_str).map(str::to_string))
                })
                .collect::<Vec<String>>()
        })
        .unwrap_or_default())
}

pub async fn list_sets(
    app: &crate::http::AppState,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let snapshot = app.learning.read(subject).await.map_err(map_learning)?;
    let imported = snapshot.user.imported_sets();
    let lang = *snapshot.user.native_language();
    let sets: Vec<Value> = dictionary::loaded_sets()
        .into_iter()
        .map(|(set_id, size)| {
            json!({
                "set_id": set_id,
                "title": set_title(&set_id, &lang),
                "kind": "jlpt",
                "size": size,
                "imported": imported.contains(&set_id),
            })
        })
        .collect();
    let (limit, offset) = super::tools::page(arguments);
    let total = sets.len();
    let next = super::tools::next_cursor(offset + limit, total);
    let sets: Vec<Value> = sets.into_iter().skip(offset).take(limit).collect();
    Ok(ok(
        json!({
            "sets": sets,
            "total": total,
            // The loaded catalogue size and how many sets the user has
            // imported (not only loaded ones) read side by side, so the
            // two numbers stop looking contradictory (task #3582 slice 4).
            "loaded_total": total,
            "imported_count": imported.len(),
            "next_cursor": next,
        }),
        &snapshot.snapshot_at,
    ))
}

fn set_title(set_id: &str, lang: &NativeLanguage) -> String {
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

/// How a mock-test item asks its question, by card kind (task #3582
/// slice 8).
fn question_type(card: &Card) -> &'static str {
    match card {
        Card::Vocabulary(_) | Card::Phrase(_) | Card::Example(_) => "recall_translation",
        Card::Kanji(_) | Card::Counter(_) => "recall_reading_form",
        Card::Grammar(_) => "recall_rule",
    }
}

/// Grammar rule search over the loaded corpus (task #3582 slice 9): a
/// case-insensitive substring over the rule pattern and its keywords,
/// an optional JLPT level, paged like the other lists.
pub async fn search_grammar_rules(
    store: &LearningStore,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let snapshot = store.read(subject).await.map_err(map_learning)?;
    let lang = *snapshot.user.native_language();
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let level_filter = match arguments.get("level").and_then(Value::as_str) {
        Some(raw) => Some(
            raw.parse::<JapaneseLevel>()
                .map_err(|_| invalid("level must be N5..N1"))?,
        ),
        None => None,
    };
    let matched: Vec<Value> = origa::dictionary::grammar::iter_grammar_rules()
        .filter(|rule| level_filter.is_none_or(|level| *rule.level() == level))
        .filter(|rule| {
            query.is_empty()
                || rule
                    .content(&lang)
                    .pattern()
                    .to_lowercase()
                    .contains(&query)
                || rule
                    .keywords()
                    .iter()
                    .flatten()
                    .any(|k| k.to_lowercase().contains(&query))
        })
        .map(|rule| {
            let content = rule.content(&lang);
            json!({
                "rule_id": rule.rule_id().to_string(),
                "pattern": content.pattern(),
                "level": format!("{:?}", rule.level()),
                "short_description": content.short_description(),
            })
        })
        .collect();
    let (limit, offset) = super::tools::page(arguments);
    let total = matched.len();
    let next = super::tools::next_cursor(offset + limit, total);
    let items: Vec<Value> = matched.into_iter().skip(offset).take(limit).collect();
    Ok(ok(
        json!({ "items": items, "total": total, "next_cursor": next }),
        &snapshot.snapshot_at,
    ))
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
        .filter(|item| super::tools::in_period(arguments, item.timestamp().date_naive()))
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

fn parse_level(arguments: &Value) -> Result<JapaneseLevel, ToolError> {
    let raw = arguments
        .get("target_jlpt")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("target_jlpt is required (N5..N1)"))?;
    raw.parse::<JapaneseLevel>()
        .map_err(|_| invalid("target_jlpt must be N5..N1"))
}

fn levels_up_to(target: JapaneseLevel) -> Vec<JapaneseLevel> {
    JapaneseLevel::ALL
        .iter()
        .copied()
        .take_while(|level| *level != target)
        .chain(std::iter::once(target))
        .collect()
}

/// The words of a level as the server loaded them.
fn level_coverage_words(level: JapaneseLevel) -> Vec<String> {
    let Some(content) = loaded_jlpt_content() else {
        return Vec::new();
    };
    content
        .words_by_level
        .get(&level)
        .map(|words| words.iter().map(|word| word.to_string()).collect())
        .unwrap_or_default()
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
        } else {
            // All gaps; callers page them with an explicit total instead
            // of a silent cap (task #3582 slice 5).
            gaps.push(word.clone());
        }
    }
    (known, total, gaps)
}

/// Minutes per day behind each daily load: the upper bounds of the
/// `load_for_minutes` bands in `tools.rs` (Maximum has no upper bound;
/// 90 is the accepted value). The forecast projects at the minutes of
/// the user's current load so forecast and load plan share one formula.
fn minutes_for_load(load: origa::domain::DailyLoad) -> u64 {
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
fn days_for_minutes(remaining: usize, minutes: u64) -> (usize, usize) {
    let per_day = ((minutes / 2) as usize).max(1);
    (per_day, remaining.div_ceil(per_day))
}

fn remaining_to(user: &User, target: JapaneseLevel) -> usize {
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

pub async fn create_mock_test(
    app: &crate::http::AppState,
    caller: &super::Caller,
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
    caller: &super::Caller,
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

pub async fn situation_set(
    store: &LearningStore,
    source: &dictionary::Source,
    subject: &str,
    arguments: &Value,
) -> ToolResult {
    let situation = arguments
        .get("situation")
        .and_then(Value::as_str)
        .unwrap_or("custom");
    let keywords: Vec<&str> = match situation {
        "interview" => vec!["面接", "履歴書", "志望"],
        "doctor" => vec!["医者", "病院", "薬", "痛い", "診察", "症状", "治療"],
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
    // Exact-word matching (task #3582 slice 7): a card matches when its
    // surface equals a situation keyword, or when the surface is a word
    // form tokenized from the custom text. Substring hits are gone; an
    // empty result is honest and says so in `note`.
    let custom_words: std::collections::HashSet<String> = if custom.is_empty() {
        Default::default()
    } else {
        tokenize_text(&custom)
            .map(|tokens| {
                tokens
                    .iter()
                    .map(|t| t.orthographic_base_form().to_string())
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut matched: Vec<(&StudyCard, Vec<String>)> = Vec::new();
    for card in snapshot.user.knowledge_set().study_cards().values() {
        let surface = card.card().content_key();
        let mut hits: Vec<String> = keywords
            .iter()
            .filter(|kw| **kw == surface)
            .map(|kw| kw.to_string())
            .collect();
        if hits.is_empty() && custom_words.contains(&surface) {
            hits.push(surface.clone());
        }
        if !hits.is_empty() {
            matched.push((card, hits));
        }
    }
    let refs: Vec<&StudyCard> = matched.iter().map(|(card, _)| *card).collect();
    dictionary::ensure_chunks(source, &refs).await;
    let items: Vec<Value> = matched
        .into_iter()
        .map(|(card, hits)| {
            let mut value = card_json(card, &lang);
            value["matched_keywords"] = json!(hits);
            value
        })
        .collect();
    let mut data = json!({
        "situation": situation,
        "match_basis": "exact_word",
        "items": items,
    });
    if data["items"]
        .as_array()
        .is_some_and(|items| items.is_empty())
    {
        data["note"] = json!(
            "no cards match this situation by exact word; the set is empty rather than filled with unrelated words"
        );
    }
    Ok(ok(data, &snapshot.snapshot_at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::DailyLoad;

    #[test]
    fn minutes_for_load_pins_the_upper_band_bounds() {
        assert_eq!(minutes_for_load(DailyLoad::Minimal), 10);
        assert_eq!(minutes_for_load(DailyLoad::Light), 20);
        assert_eq!(minutes_for_load(DailyLoad::Medium), 35);
        assert_eq!(minutes_for_load(DailyLoad::Hard), 50);
        assert_eq!(minutes_for_load(DailyLoad::Heavy), 70);
        assert_eq!(minutes_for_load(DailyLoad::Maximum), 90);
    }

    #[test]
    fn days_for_minutes_matches_the_load_plan_arithmetic() {
        // 1487 words at 20 minutes a day: 10 new cards a day, 149 days.
        assert_eq!(days_for_minutes(1487, 20), (10, 149));
        assert_eq!(days_for_minutes(0, 20), (10, 0));
        assert_eq!(days_for_minutes(5, 1), (1, 5));
    }
}
