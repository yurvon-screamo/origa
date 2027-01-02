use super::super::super::types::{
    ContrastOption, KanjiMeaningCard, LessonCardView, QuizCard, QuizMode, QuizOption,
};
use super::super::QUIZ_OPTIONS_COUNT;
use crate::dictionary::kanji::{get_kanji_info, get_kanji_list};
use crate::domain::knowledge::kanji_structure::{distinguishing, neighbours};
use crate::domain::value_objects::NativeLanguage;
use crate::domain::{Card, OrigaError};
use rand::Rng;
use rand::seq::SliceRandom;

/// Kanji meaning quiz (uwuwu #3447, US-2): the correct meaning plus the
/// meanings of the three closest orthographic neighbours. A neighbour
/// whose meaning coincides with the target's is skipped; when fewer than
/// three neighbours exist, same-level kanji fill the options. No
/// structure data loaded means no neighbours — the level fill covers it.
/// Fewer than three distractors overall degrades to the plain showing.
pub(crate) fn generate_kanji_meaning(
    original_card: Card,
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
    let target: Option<char> = (text.len() == 1).then_some(text[0]);
    let Some(target) = target else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let Ok(info) = get_kanji_info(kanji_card.kanji().text()) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let correct_text = info.description(lang);
    if correct_text.is_empty() {
        return Ok(LessonCardView::Normal(original_card));
    }

    let needed = QUIZ_OPTIONS_COUNT.saturating_sub(1);
    let mut contrast: Vec<ContrastOption> = Vec::with_capacity(needed);
    let mut seen_texts = vec![correct_text.clone()];

    let mut push_option = |text: String, kanji: char, contrast: &mut Vec<ContrastOption>| {
        if seen_texts.contains(&text) {
            return;
        }
        seen_texts.push(text.clone());
        let (target_differing, own_differing) =
            distinguishing(target, kanji).unwrap_or_else(|| (Vec::new(), Vec::new()));
        contrast.push(ContrastOption::new(
            text,
            kanji,
            target_differing,
            own_differing,
        ));
    };

    for neighbour in neighbours(target, 16) {
        if contrast.len() >= needed {
            break;
        }
        if let Ok(neighbour_info) = get_kanji_info(&neighbour.to_string()) {
            let text = neighbour_info.description(lang);
            if !text.is_empty() {
                let differing = distinguishing(target, neighbour);
                if differing.is_some() {
                    push_option(text, neighbour, &mut contrast);
                }
            }
        }
    }
    if contrast.len() < needed {
        // Level fill: neighbours without a recorded difference still serve
        // as distractors, then arbitrary same-level kanji.
        let mut pool: Vec<char> = neighbours(target, 16)
            .into_iter()
            .filter(|n| *n != target)
            .collect();
        let level_kanji: Vec<char> = get_kanji_list(info.jlpt())
            .iter()
            .map(|i| i.kanji())
            .collect();
        pool.extend(level_kanji.iter().copied());
        for candidate in pool {
            if contrast.len() >= needed {
                break;
            }
            if candidate == target || contrast.iter().any(|o| o.kanji() == candidate) {
                continue;
            }
            if let Ok(candidate_info) = get_kanji_info(&candidate.to_string()) {
                let text = candidate_info.description(lang);
                if !text.is_empty() {
                    push_option(text, candidate, &mut contrast);
                }
            }
        }
    }
    if contrast.len() < needed {
        return Ok(LessonCardView::Normal(original_card));
    }

    let mut options: Vec<QuizOption> = contrast
        .iter()
        .map(|o| QuizOption::new_simple(o.text().to_string(), false))
        .collect();
    options.push(QuizOption::new_simple(correct_text, true));
    options.shuffle(rng);

    let quiz = QuizCard::new(original_card.clone(), options, QuizMode::Single);
    Ok(LessonCardView::KanjiMeaning(KanjiMeaningCard::new(
        original_card,
        quiz,
        contrast,
    )))
}
