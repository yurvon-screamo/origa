use super::super::super::types::{KanjiWordReadingCard, LessonCardView};
use super::quiz::answer_display_text;
use super::reading_options::word_reading_options;
use super::reading_parts::reading_parts_from_entry;
use crate::dictionary::furigana_dict::get_furigana_dict;
use crate::dictionary::kanji::get_kanji_info;
use crate::dictionary::pitch_audio::get_audio_for_word;
use crate::dictionary::removed_popular_words::REMOVED_POPULAR_WORDS;
use crate::domain::japanese::JapaneseChar;
use crate::domain::knowledge::KnowledgeSet;
use crate::domain::value_objects::NativeLanguage;
use crate::domain::{Card, OrigaError};
use rand::Rng;

/// Kanji word-reading step (uwuwu #3447, US-3): one word containing the
/// studied kanji, read whole, with the target reading swapped in the
/// distractors. Deck words win (fewest already-known kanji first, then
/// the word text); the kanji's popular words are the fallback, audit-
/// removed words excluded. No aligned word degrades to the plain showing.
pub(crate) fn generate_kanji_reading_word(
    original_card: Card,
    knowledge_set: &KnowledgeSet,
    lang: &NativeLanguage,
    rng: &mut impl Rng,
) -> Result<LessonCardView, OrigaError> {
    let kanji_card = match &original_card {
        Card::Kanji(kc) => kc,
        Card::Vocabulary(_)
        | Card::Grammar(_)
        | Card::Phrase(_)
        | Card::Counter(_)
        | Card::Example(_) => return Ok(LessonCardView::Normal(original_card)),
    };
    let text: Vec<char> = kanji_card.kanji().text().chars().collect();
    let Some(&target) = text.first().filter(|_| text.len() == 1) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let Ok(info) = get_kanji_info(kanji_card.kanji().text()) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let Some(dict) = get_furigana_dict() else {
        return Ok(LessonCardView::Normal(original_card));
    };

    let known = knowledge_set.get_known_kanji();
    let mut deck_words: Vec<(usize, usize, String)> = knowledge_set
        .study_cards()
        .values()
        .filter_map(|study_card| match study_card.card() {
            Card::Vocabulary(vocab) if vocab.word().text().contains(target) => {
                let known_in_word = vocab
                    .word()
                    .text()
                    .chars()
                    .filter(|c| c.is_kanji() && *c != target && known.contains(c))
                    .count();
                // Frequency proxy: the kanji's popular_words are ordered by
                // corpus frequency, so a word's rank there is its
                // frequency; a deck word outside the list is rarer than
                // every listed one (plan: «затем частота»).
                let rank = info
                    .popular_words()
                    .iter()
                    .position(|w| w == vocab.word().text())
                    .unwrap_or(usize::MAX);
                Some((known_in_word, rank, vocab.word().text().to_string()))
            },
            _ => None,
        })
        .collect();
    deck_words.sort();
    deck_words.dedup_by(|a, b| a.2 == b.2);

    let translations = info.popular_words_with_translations(lang);
    let mut candidates: Vec<(String, String)> = deck_words
        .into_iter()
        .map(|(_, _, word)| {
            let translation = knowledge_set
                .study_cards()
                .iter()
                .find_map(|(_, sc)| match sc.card() {
                    Card::Vocabulary(v) if v.word().text() == word => {
                        v.answer(lang).ok().map(|a| answer_display_text(&a))
                    },
                    _ => None,
                })
                .unwrap_or_default();
            (word, translation)
        })
        .collect();
    for popular in info.popular_words() {
        if !popular.contains(target) || REMOVED_POPULAR_WORDS.contains(&popular.as_str()) {
            continue;
        }
        if candidates.iter().any(|(word, _)| word == popular) {
            continue;
        }
        let translation = translations
            .iter()
            .find(|p| p.word() == popular)
            .map(|p| p.translation().to_string())
            .unwrap_or_default();
        candidates.push((popular.clone(), translation));
    }

    for (word, translation) in candidates {
        for entry in dict.lookup_word(&word) {
            let Some(parts) = reading_parts_from_entry(&word, &entry) else {
                continue;
            };
            let Some(target_index) = parts
                .iter()
                .position(|p| p.is_kanji && p.text == target.to_string())
            else {
                continue;
            };
            let Some(options) = word_reading_options(target, info, &parts, target_index, dict, rng)
            else {
                continue;
            };
            let target_pos = word.chars().position(|c| c == target).unwrap_or(0);
            let audio = get_audio_for_word(&word).map(|entry| entry.file().to_string());
            return Ok(LessonCardView::KanjiWordReading(KanjiWordReadingCard::new(
                original_card,
                word,
                translation,
                options,
                target_pos,
                audio,
            )));
        }
    }
    Ok(LessonCardView::Normal(original_card))
}
