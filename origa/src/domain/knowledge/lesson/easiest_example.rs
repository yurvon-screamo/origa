//! Выбор самого лёгкого примера для премьеры (uwuwu#3104, UC-3104-4, #528).

use std::collections::{HashMap, HashSet};

use crate::domain::Card;
use crate::domain::StudyCard;
use crate::domain::tokenize_text;

/// Кандидат примера: предложение и положение слова в нём.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExampleCandidate {
    pub sentence_id: u32,
    pub start: i32,
    pub end: i32,
}

/// Каждое слово словарных карт колоды: изученных и в работе.
pub fn deck_vocabulary_words(study_cards: &HashMap<ulid::Ulid, StudyCard>) -> HashSet<String> {
    study_cards
        .values()
        .filter_map(|study_card| match study_card.card() {
            Card::Vocabulary(vocabulary) => Some(vocabulary.word().text().to_string()),
            _ => None,
        })
        .collect()
}

/// Число содержательных слов предложения, у которых и базовая, и
/// поверхностная форма не входят в `known`. Нетокенизируемое предложение
/// считается худшим: `usize::MAX`.
pub fn count_unknown_words(sentence: &str, known: &HashSet<String>) -> usize {
    let Ok(tokens) = tokenize_text(sentence) else {
        return usize::MAX;
    };
    tokens
        .iter()
        .filter(|token| token.part_of_speech().is_vocabulary_word())
        .filter(|token| {
            !known.contains(token.orthographic_base_form())
                && !known.contains(token.orthographic_surface_form())
        })
        .count()
}

/// Кандидат с наименьшим числом неизвестных слов; при равенстве первый
/// в порядке индекса.
pub fn pick_easiest_example(
    candidates: Vec<(ExampleCandidate, usize)>,
) -> Option<ExampleCandidate> {
    candidates
        .into_iter()
        .min_by_key(|(_, score)| *score)
        .map(|(candidate, _)| candidate)
}
