use crate::dictionary::grammar::get_rule_by_id;
use crate::dictionary::kanji::{get_kanji_info, get_kanji_list};
use crate::domain::grammar::apply_format_actions;
use crate::domain::knowledge::KnowledgeSet;
use crate::domain::value_objects::{CardAnswer, NativeLanguage};
use crate::domain::{
    Card, OrigaError, PartOfSpeech, find_known_vocab_words_for_pos, generate_grammar_distractors,
};
use rand::{Rng, prelude::IndexedRandom, seq::SliceRandom};

use crate::domain::knowledge::kanji_structure::{distinguishing, neighbours};

use super::super::types::{
    ContrastOption, CounterBindingItem, GrammarInfo, GrammarQuizCard, KanjiMeaningCard,
    LessonCardView, QuizCard, QuizMode, QuizOption, YesNoCard,
};
use super::QUIZ_OPTIONS_COUNT;

fn answer_display_text(answer: &CardAnswer) -> String {
    answer.text_projection()
}

pub(crate) fn generate_quiz(
    original_card: Card,
    same_type_cards: &[Card],
    lang: &NativeLanguage,
    rng: &mut impl Rng,
) -> Result<LessonCardView, OrigaError> {
    match &original_card {
        Card::Vocabulary(_) | Card::Kanji(_) | Card::Grammar(_) | Card::Phrase(_) => {},
        // Счётный суффикс не попадает в квиз-генераторы: его показ —
        // всегда Normal (ветка нужна только для exhaustiveness).
        // Пример-карта (#528 v3) — то же: её показ всегда Example-вью.
        Card::Counter(_) | Card::Example(_) => {},
    }

    let correct_answer = original_card.answer(lang)?;
    let correct_text = answer_display_text(&correct_answer);

    let needed_distractors = QUIZ_OPTIONS_COUNT.saturating_sub(1);
    let selected_distractors = collect_pos_filtered_distractors(
        &original_card,
        same_type_cards,
        &correct_text,
        lang,
        needed_distractors,
        rng,
    );

    if selected_distractors.len() < needed_distractors {
        return Ok(LessonCardView::Normal(original_card));
    }

    let mut options: Vec<QuizOption> = selected_distractors
        .into_iter()
        .map(|text| QuizOption::new_simple(text, false))
        .collect();

    options.push(QuizOption::new_simple(correct_text, true));
    options.shuffle(rng);

    let quiz = QuizCard::new(original_card, options, QuizMode::Single);
    Ok(LessonCardView::Quiz(quiz))
}

fn collect_pos_filtered_distractors(
    original_card: &Card,
    same_type_cards: &[Card],
    correct_answer_text: &str,
    lang: &NativeLanguage,
    needed: usize,
    rng: &mut impl Rng,
) -> Vec<String> {
    let target_pos: Option<PartOfSpeech> = match original_card {
        Card::Vocabulary(vc) => vc.part_of_speech().ok(),
        _ => None,
    };

    let (mut same_pos, mut other): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());

    for card in same_type_cards {
        let answer_text = match card.answer(lang).ok() {
            Some(a) if answer_display_text(&a) != correct_answer_text => answer_display_text(&a),
            _ => continue,
        };

        match target_pos {
            Some(ref pos) => {
                let card_pos = match card {
                    Card::Vocabulary(vc) => vc.part_of_speech().ok(),
                    _ => None,
                };
                if card_pos.as_ref() == Some(pos) {
                    same_pos.push(answer_text);
                } else {
                    other.push(answer_text);
                }
            },
            None => same_pos.push(answer_text),
        }
    }

    same_pos.shuffle(rng);
    other.shuffle(rng);

    let mut result: Vec<String> = same_pos.into_iter().take(needed).collect();
    if result.len() < needed {
        result.extend(other.into_iter().take(needed - result.len()));
    }

    result
}

pub(crate) fn generate_yesno(
    original_card: Card,
    same_type_cards: &[Card],
    lang: &NativeLanguage,
    rng: &mut impl Rng,
) -> Result<LessonCardView, OrigaError> {
    // uwuwu #3447: yes/no is a vocabulary format only. A kanji that
    // reaches this generator keeps its plain showing.
    if matches!(original_card, Card::Kanji(_)) {
        return Ok(LessonCardView::Normal(original_card));
    }
    match &original_card {
        Card::Vocabulary(_) | Card::Grammar(_) | Card::Phrase(_) => {},
        // Счётный суффикс не попадает в квиз-генераторы: его показ —
        // всегда Normal (ветка нужна только для exhaustiveness).
        // Пример-карта (#528 v3) — то же: её показ всегда Example-вью.
        Card::Kanji(_) | Card::Counter(_) | Card::Example(_) => {},
    }

    let question = original_card.question(lang)?;
    let correct_answer = original_card.answer(lang)?;
    let correct_text = answer_display_text(&correct_answer);

    let is_correct = rng.random_bool(0.5);

    let statement_answer = if is_correct {
        correct_text
    } else {
        let distractors = collect_pos_filtered_distractors(
            &original_card,
            same_type_cards,
            &correct_text,
            lang,
            1,
            rng,
        );
        let Some(statement_answer) = distractors.into_iter().next() else {
            return Ok(LessonCardView::Normal(original_card));
        };
        statement_answer
    };

    let word = question.text().to_string();

    Ok(LessonCardView::YesNo(YesNoCard::new(
        original_card,
        word,
        statement_answer,
        is_correct,
    )))
}

pub(crate) fn generate_phrase_quiz(
    original_card: Card,
    same_type_cards: &[Card],
    lang: &NativeLanguage,
    rng: &mut impl Rng,
) -> Option<LessonCardView> {
    let phrase_card = match &original_card {
        Card::Phrase(pc) => pc,
        Card::Vocabulary(_)
        | Card::Kanji(_)
        | Card::Grammar(_)
        | Card::Counter(_)
        | Card::Example(_) => return None,
    };

    let audio_file = format!("{}.opus", phrase_card.phrase_id());
    let correct_text = answer_display_text(&original_card.answer(lang).ok()?);

    // Кандидаты упорядочены по corpus phrase_id до перемешивания:
    // порядок `same_type_cards` — сортировка по id карты хранилища, а
    // эти id генерируются при импорте, то есть случайны между
    // профилями и запусками; под seed дистракторы обязаны совпадать.
    let mut candidates: Vec<(ulid::Ulid, String)> = same_type_cards
        .iter()
        .filter_map(|c| match c {
            Card::Example(_) => None,
            Card::Phrase(phrase_card) => c
                .answer(lang)
                .ok()
                .map(|a| (*phrase_card.phrase_id(), answer_display_text(&a)))
                .filter(|(_, text)| text != &correct_text),
            Card::Vocabulary(_) | Card::Kanji(_) | Card::Grammar(_) | Card::Counter(_) => None,
        })
        .collect();
    candidates.sort_by_key(|(phrase_id, _)| *phrase_id);
    let mut distractors: Vec<String> = candidates.into_iter().map(|(_, text)| text).collect();

    if distractors.is_empty() {
        return None;
    }

    distractors.shuffle(rng);

    let max_distractors = QUIZ_OPTIONS_COUNT.saturating_sub(1);
    let selected: Vec<String> = distractors.into_iter().take(max_distractors).collect();

    let mut options: Vec<QuizOption> = selected
        .into_iter()
        .map(|text| QuizOption::new_simple(text, false))
        .collect();

    options.push(QuizOption::new_simple(correct_text, true));
    options.shuffle(rng);

    Some(LessonCardView::PhraseListen {
        card: original_card,
        audio_file,
        options,
    })
}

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

pub(crate) fn generate_grammar_quiz(
    original_card: Card,
    knowledge_set: &KnowledgeSet,
    lang: &NativeLanguage,
    rng: &mut impl Rng,
) -> Result<LessonCardView, OrigaError> {
    let grammar_rule_card = match &original_card {
        Card::Grammar(grc) => grc,
        Card::Vocabulary(_)
        | Card::Kanji(_)
        | Card::Phrase(_)
        | Card::Counter(_)
        | Card::Example(_) => {
            return Ok(LessonCardView::Normal(original_card));
        },
    };

    let rule = get_rule_by_id(grammar_rule_card.rule_id()).ok_or_else(|| {
        OrigaError::GrammarRuleNotFound {
            rule_id: *grammar_rule_card.rule_id(),
        }
    })?;

    let Some(format_map) = rule.format_map() else {
        return Ok(LessonCardView::Normal(original_card));
    };

    let supported_pos: Vec<&PartOfSpeech> = format_map.keys().collect();
    let applicable_pos = grammar_rule_card
        .apply_to()
        .iter()
        .find(|pos| supported_pos.contains(pos))
        .cloned()
        .ok_or_else(|| OrigaError::GrammarFormatError {
            reason: "No supported part of speech".to_string(),
        })?;

    let matching_vocab = find_known_vocab_words_for_pos(knowledge_set, &applicable_pos);
    if matching_vocab.is_empty() {
        return Ok(LessonCardView::Normal(original_card));
    }

    let word_text = matching_vocab
        .choose(rng)
        .unwrap_or(&matching_vocab[0])
        .clone();

    let Some(rules) = format_map.get(&applicable_pos) else {
        return Ok(LessonCardView::Normal(original_card));
    };

    let correct_text = apply_format_actions(&word_text, rules, &applicable_pos)?;

    let needed_distractors = QUIZ_OPTIONS_COUNT.saturating_sub(1);
    let distractors = generate_grammar_distractors(
        rules,
        &word_text,
        &applicable_pos,
        &correct_text,
        needed_distractors,
    );

    if distractors.len() < needed_distractors {
        return Ok(LessonCardView::Normal(original_card));
    }

    let mut options: Vec<QuizOption> = distractors
        .into_iter()
        .map(|text| QuizOption::new_simple(text, false))
        .collect();
    options.push(QuizOption::new_simple(correct_text, true));
    options.shuffle(rng);

    let quiz = QuizCard::new(original_card.clone(), options, QuizMode::Single);

    let grammar_title = grammar_rule_card
        .pattern(lang)
        .map(|q| q.text().to_string())
        .unwrap_or_else(|_| grammar_rule_card.rule_id().to_string());
    let grammar_desc = grammar_rule_card
        .description(lang)
        .map(|a| answer_display_text(&a))
        .unwrap_or_default();

    let grammar_info = GrammarInfo::new(
        Some(*grammar_rule_card.rule_id()),
        grammar_title,
        grammar_desc,
    );

    let grammar_quiz = GrammarQuizCard::new(original_card, grammar_info, word_text, quiz);

    Ok(LessonCardView::GrammarQuiz(grammar_quiz))
}

/// Состав пачки связок (issue #415): состав — `CounterCard::binding_showcase`
/// (due по возрастанию срока, затем новички); ПОРЯДОК показов перемешан
/// (юзер-репорт 0.8.0-rc: числовой порядок 1..10 был подсказкой «иду по
/// кругу»). Пустая пачка невозможна при правильной выборке
/// (`is_review_due`); safe-default показа — семантический Normal.
pub(crate) fn generate_counter_binding_items(
    card: &Card,
    rng: &mut impl Rng,
) -> Vec<CounterBindingItem> {
    match card {
        Card::Counter(counter) => {
            let mut numbers = counter.binding_showcase();
            numbers.shuffle(rng);
            numbers.into_iter().map(CounterBindingItem::new).collect()
        },
        _ => Vec::new(),
    }
}
