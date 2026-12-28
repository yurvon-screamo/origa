//! Готовность фразы к созданию после оценки слова (uwuwu#3104, UC-3104-3).

use std::collections::{HashMap, HashSet};

use ulid::Ulid;

use crate::dictionary::phrase::{get_phrases_by_token, is_phrases_loaded};
use crate::domain::{StudyCard, find_vocabulary_card_by_word};
use crate::use_cases::collect_known_grammar_rules;

/// Фразы для слова `word`, у которых каждый токен является известным словом
/// колоды (порог `is_known_card`), каждое правило грамматики известно, и
/// карточки которых ещё нет (`existing` — id фраз с карточками).
pub fn ready_phrases_for_word(
    word: &str,
    study_cards: &HashMap<Ulid, StudyCard>,
    existing: &HashSet<Ulid>,
) -> Vec<Ulid> {
    if !is_phrases_loaded() {
        return Vec::new();
    }

    let known_grammar = collect_known_grammar_rules(study_cards);

    get_phrases_by_token(word)
        .iter()
        .filter(|entry| {
            !existing.contains(entry.id())
                && entry
                    .tokens()
                    .iter()
                    .all(|token| is_known_vocabulary_word(token, study_cards))
                && entry
                    .grammar_rules()
                    .iter()
                    .all(|rule_id| known_grammar.contains(rule_id))
        })
        .map(|entry| *entry.id())
        .collect()
}

fn is_known_vocabulary_word(word: &str, study_cards: &HashMap<Ulid, StudyCard>) -> bool {
    find_vocabulary_card_by_word(study_cards, word)
        .is_some_and(|(_, study_card)| study_card.memory().is_known_card())
}
