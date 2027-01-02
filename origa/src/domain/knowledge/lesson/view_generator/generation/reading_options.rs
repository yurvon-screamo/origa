use super::super::super::types::QuizOption;
use super::super::QUIZ_OPTIONS_COUNT;
use super::kun_reading::target_reading_candidates;
use super::reading_parts::ReadingPart;
use crate::dictionary::furigana_dict::FuriganaStore;
use crate::dictionary::kanji::KanjiInfo;
use crate::domain::hiragana_to_katakana;
use crate::domain::japanese::katakana_to_hiragana;
use rand::Rng;
use rand::seq::SliceRandom;

pub(super) fn convert_script(reading: &str, like: &str) -> String {
    if like.chars().any(|c| ('\u{30A1}'..='\u{30FF}').contains(&c)) {
        hiragana_to_katakana(reading)
    } else {
        katakana_to_hiragana(reading)
    }
}

pub(super) fn whole_reading(
    parts: &[ReadingPart],
    target_index: usize,
    replacement: &str,
) -> String {
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            if i == target_index {
                replacement
            } else {
                &part.reading
            }
        })
        .collect()
}

/// Builds the four whole-word reading options for one aligned word, or
/// `None` when the target does not align alone or distractors run out.
pub(super) fn word_reading_options(
    target: char,
    info: &KanjiInfo,
    parts: &[ReadingPart],
    target_index: usize,
    dict: &FuriganaStore,
    rng: &mut impl Rng,
) -> Option<Vec<QuizOption>> {
    let slot = &parts[target_index];
    if slot.text != target.to_string() {
        return None;
    }
    let correct = whole_reading(parts, target_index, &slot.reading);
    let mut distractors: Vec<String> = Vec::new();
    for candidate in target_reading_candidates(target, info, &slot.reading, dict) {
        let variant = whole_reading(parts, target_index, &candidate);
        if variant != correct && !distractors.contains(&variant) {
            distractors.push(variant);
        }
        if distractors.len() == QUIZ_OPTIONS_COUNT - 1 {
            break;
        }
    }
    if distractors.len() < QUIZ_OPTIONS_COUNT - 1 {
        return None;
    }
    let mut options: Vec<QuizOption> = distractors
        .into_iter()
        .map(|text| QuizOption::new_simple(text, false))
        .collect();
    options.push(QuizOption::new_simple(correct, true));
    options.shuffle(rng);
    Some(options)
}
