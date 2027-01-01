use crate::dictionary::grammar::get_rule_by_id;
use crate::dictionary::kanji::{KanjiInfo, get_kanji_info, get_kanji_list};
use crate::domain::grammar::apply_format_actions;
use crate::domain::knowledge::KnowledgeSet;
use crate::domain::value_objects::{CardAnswer, NativeLanguage};
use crate::domain::{
    Card, OrigaError, PartOfSpeech, find_known_vocab_words_for_pos, generate_grammar_distractors,
};
use rand::{Rng, prelude::IndexedRandom, seq::SliceRandom};

use std::collections::HashMap;

use crate::dictionary::furigana_dict::{FuriganaEntry, FuriganaStore, get_furigana_dict};
use crate::dictionary::pitch_audio::get_audio_for_word;
use crate::dictionary::removed_popular_words::REMOVED_POPULAR_WORDS;
use crate::domain::hiragana_to_katakana;
use crate::domain::japanese::{JapaneseChar, katakana_to_hiragana};
use crate::domain::knowledge::kanji_structure::{distinguishing, neighbours};

use super::super::types::{
    ConstructorZone, ContrastOption, CounterBindingItem, GrammarInfo, GrammarQuizCard,
    KanjiMeaningCard, KanjiWordReadingCard, KanjiWritingCard, LessonCardView, QuizCard, QuizMode,
    QuizOption, YesNoCard,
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

/// One run of a word: a kanji run or a kana run, with its slice of the
/// whole-word reading.
struct ReadingPart {
    text: String,
    reading: String,
    is_kanji: bool,
}

/// Splits a word and its reading into kana/kanji runs with aligned
/// readings. Kana runs match the reading literally; a kanji run takes
/// everything up to the next kana anchor (or the end). `None` when the
/// reading does not fit the word shape.
fn reading_parts(word: &str, reading: &str) -> Option<Vec<ReadingPart>> {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for ch in word.chars() {
        let kanji = ch.is_kanji();
        match runs.last_mut() {
            Some((last_kanji, text)) if *last_kanji == kanji => text.push(ch),
            _ => runs.push((kanji, ch.to_string())),
        }
    }
    let reading_chars: Vec<char> = reading.chars().collect();
    let mut parts = Vec::with_capacity(runs.len());
    let mut pos = 0usize;
    for (index, (is_kanji, text)) in runs.iter().enumerate() {
        if !is_kanji {
            let len = text.chars().count();
            let slice: String = reading_chars.get(pos..pos + len)?.iter().collect();
            if slice != *text {
                return None;
            }
            pos += len;
            parts.push(ReadingPart {
                text: text.clone(),
                reading: slice,
                is_kanji: false,
            });
            continue;
        }
        // The kanji run ends where the following kana run begins in the
        // reading; the last run takes the remainder.
        let end = match runs.get(index + 1) {
            None => reading_chars.len(),
            Some((_, anchor)) => {
                let anchor_chars: Vec<char> = anchor.chars().collect();
                let mut found = None;
                let mut scan = pos;
                while scan + anchor_chars.len() <= reading_chars.len() {
                    if reading_chars[scan..scan + anchor_chars.len()] == anchor_chars[..] {
                        found = Some(scan);
                        break;
                    }
                    scan += 1;
                }
                found?
            },
        };
        let slice: String = reading_chars.get(pos..end)?.iter().collect();
        if slice.is_empty() {
            return None;
        }
        pos = end;
        parts.push(ReadingPart {
            text: text.clone(),
            reading: slice,
            is_kanji: true,
        });
    }
    (pos == reading_chars.len()).then_some(parts)
}

/// Parts from a dictionary entry's per-kanji reading spans: adjacent
/// kanji (相手) stay separate pieces, unlike the run alignment. Gaps
/// between spans must be kana (okurigana) — their reading is themselves.
/// The composed readings must reproduce the entry reading.
fn reading_parts_from_entry(
    word: &str,
    entry: &crate::dictionary::furigana_dict::FuriganaEntry,
) -> Option<Vec<ReadingPart>> {
    if entry.reading_spans.is_empty() {
        return reading_parts(word, &entry.reading);
    }
    let chars: Vec<char> = word.chars().collect();
    let fits = entry
        .reading_spans
        .iter()
        .all(|s| s.end_index < chars.len() && s.start_index <= s.end_index);
    if !fits {
        return None;
    }
    let mut parts = Vec::new();
    let mut last_end = 0usize;
    let kana_gap = |from: usize, to: usize, parts: &mut Vec<ReadingPart>| -> Option<()> {
        if from >= to {
            return Some(());
        }
        let gap: String = chars[from..to].iter().collect();
        if gap.chars().any(|c| c.is_kanji()) {
            return None;
        }
        parts.push(ReadingPart {
            text: gap.clone(),
            reading: gap,
            is_kanji: false,
        });
        Some(())
    };
    for span in &entry.reading_spans {
        kana_gap(last_end, span.start_index, &mut parts)?;
        let text: String = chars[span.start_index..=span.end_index].iter().collect();
        parts.push(ReadingPart {
            text,
            reading: span.text.clone(),
            is_kanji: true,
        });
        last_end = span.end_index + 1;
    }
    kana_gap(last_end, chars.len(), &mut parts)?;
    let composed: String = parts.iter().map(|p| p.reading.as_str()).collect();
    (composed == entry.reading).then_some(parts)
}

fn convert_script(reading: &str, like: &str) -> String {
    if like.chars().any(|c| ('\u{30A1}'..='\u{30FF}').contains(&c)) {
        hiragana_to_katakana(reading)
    } else {
        katakana_to_hiragana(reading)
    }
}

/// Segment of a kun reading (uwuwu #3484): the reading body without the
/// kanji's own okurigana, so splicing it into a word never doubles the
/// word okurigana. The corpus stores full kun forms with no segment
/// dot, so the body is the furigana span at position 0 of a word that
/// starts with the kanji and reads exactly `full_reading` (the
/// `kun_body_candidates` precedent in `utils`); a dotted reading cuts
/// at the first dot first. Exactly one distinct body wins; zero or
/// several distinct bodies drop the candidate.
pub(super) fn kun_segment(
    kanji: char,
    full_reading: &str,
    entries: &[FuriganaEntry],
) -> Option<String> {
    if let Some((body, _)) = full_reading.split_once('.') {
        return (!body.is_empty()).then(|| body.to_string());
    }
    let normalized = katakana_to_hiragana(full_reading);
    let mut bodies: Vec<String> = Vec::new();
    for entry in entries {
        if !entry.text.starts_with(kanji) || katakana_to_hiragana(&entry.reading) != normalized {
            continue;
        }
        for span in &entry.reading_spans {
            if span.start_index == 0 && !span.text.is_empty() {
                let body = katakana_to_hiragana(&span.text);
                if !bodies.contains(&body) {
                    bodies.push(body);
                }
            }
        }
    }
    if bodies.len() == 1 {
        bodies.pop()
    } else {
        None
    }
}

fn whole_reading(parts: &[ReadingPart], target_index: usize, replacement: &str) -> String {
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

/// Candidate segments for the target slot: the kanji's other non-rare
/// readings first, then its neighbours', then same-level kanji readings,
/// each converted to the script of the slot reading. On-readings enter
/// as they are; kun-readings enter as their segment (uwuwu #3484), the
/// rarity check running on the full reading before extraction. The
/// prefixed furigana entries are memoized per kanji for the call.
pub(super) fn target_reading_candidates(
    target: char,
    info: &KanjiInfo,
    slot_reading: &str,
    dict: &FuriganaStore,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut memo: HashMap<char, Vec<FuriganaEntry>> = HashMap::new();
    let push_from = |kanji: char, out: &mut Vec<String>, memo: &mut HashMap<_, _>| {
        if let Ok(other) = get_kanji_info(&kanji.to_string()) {
            let entries = memo
                .entry(kanji)
                .or_insert_with(|| dict.lookup_prefixed(&kanji.to_string()));
            let readings = other
                .on_readings()
                .iter()
                .map(|reading| (reading, false))
                .chain(other.kun_readings().iter().map(|reading| (reading, true)));
            for (reading, is_kun) in readings {
                if other.is_rare_reading(reading) {
                    continue;
                }
                let segment = if is_kun {
                    kun_segment(kanji, reading, entries)
                } else {
                    Some(reading.clone())
                };
                let Some(segment) = segment else {
                    continue;
                };
                let converted = convert_script(&segment, slot_reading);
                if !out.contains(&converted) {
                    out.push(converted);
                }
            }
        }
    };
    push_from(target, &mut out, &mut memo);
    for neighbour in neighbours(target, 16) {
        push_from(neighbour, &mut out, &mut memo);
    }
    for same_level in get_kanji_list(info.jlpt())
        .iter()
        .map(|i| i.kanji())
        .take(64)
    {
        push_from(same_level, &mut out, &mut memo);
    }
    out
}

/// Builds the four whole-word reading options for one aligned word, or
/// `None` when the target does not align alone or distractors run out.
fn word_reading_options(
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

/// Flattened leaf texts of a structure subtree, in reading order.
fn subtree_leaves(node: &crate::dictionary::kanji_structure::IdsNode) -> Vec<String> {
    match node {
        crate::dictionary::kanji_structure::IdsNode::Leaf(text) => vec![text.clone()],
        crate::dictionary::kanji_structure::IdsNode::Group { children, .. } => {
            children.iter().flat_map(subtree_leaves).collect()
        },
    }
}

fn leaf_layout(
    node: &crate::dictionary::kanji_structure::IdsNode,
) -> crate::dictionary::kanji_structure::Layout {
    match node {
        crate::dictionary::kanji_structure::IdsNode::Group { layout, .. } => *layout,
        crate::dictionary::kanji_structure::IdsNode::Leaf(_) => {
            crate::dictionary::kanji_structure::Layout::LeftRight
        },
    }
}

/// A stroke glyph — a piece a learner reads as a stroke, not as a
/// component. Explicit stroke code points only; radical-supplement and
/// Kangxi forms (⺌, ⺼) are components a learner sees as parts, so a
/// kanji built from them keeps its constructor step (review round 2).
pub(crate) fn is_stroke_component(ch: char) -> bool {
    matches!(
        ch,
        '一' | '丨' | '丿' | '丶' | '乙' | '乀' | '乁' | '乚' | '乛' | '亅' | '㇀'
    ) || matches!(ch as u32, 0x31C0..=0x31E3)
}

/// Whether the kanji gets a constructor step (uwuwu #3447, US-4 and
/// design decision 5): renderability of the tiles is a property of the
/// shipped data (the builder script filters records against the font
/// cmaps; the pin is `scripts/tests/test_kanji_ids_tiles.py`), and the
/// record must not be a bare stroke decomposition — a kanji that is
/// itself a component (人 = 丿 + 乀, 十 = 一 + 丨) has no writing step,
/// the owner's choice of 31.12 (comment 12961, «1, ок»: «конструктор из
/// черт не строится»).
pub(crate) fn has_constructor(leaves: &[char]) -> bool {
    !leaves.is_empty() && !leaves.iter().all(|ch| is_stroke_component(*ch))
}

/// Kanji constructor step (uwuwu #3447, US-4): zones are the direct
/// children of the structure root; tiles are the kanji's own components
/// plus look-alike neighbours' components, capped at eight. A kanji
/// without a usable record degrades to the plain showing (the review
/// then has no writing step — design decision 5).
pub(crate) fn generate_kanji_writing(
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
    let Some(&target) = text.first().filter(|_| text.len() == 1) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let Some(root) = crate::dictionary::kanji_structure::kanji_structure(target) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let crate::dictionary::kanji_structure::IdsNode::Group {
        layout: root_layout,
        children,
    } = root
    else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let Ok(info) = get_kanji_info(kanji_card.kanji().text()) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let leaf_texts: Vec<String> = children.iter().flat_map(subtree_leaves).collect();
    let leaves: Vec<char> = leaf_texts.iter().flat_map(|t| t.chars()).collect();
    if !has_constructor(&leaves) {
        // Stroke-only record (人, 十): the owner's «шаг выпадает» rule.
        // Debug-logged so the class stays countable in telemetry.
        tracing::debug!(kanji = %target, leaves = leaves.len(), "no constructor step: stroke-only decomposition");
        return Ok(LessonCardView::Normal(original_card));
    }

    let zones: Vec<ConstructorZone> = children
        .iter()
        .enumerate()
        .map(|(id, child)| {
            let leaves = subtree_leaves(child);
            let answer: String = leaves.concat();
            ConstructorZone::new(id, leaf_layout(child), leaves, answer)
        })
        .collect();
    if zones.is_empty() {
        return Ok(LessonCardView::Normal(original_card));
    }

    let mut tiles: Vec<char> = zones
        .iter()
        .flat_map(|zone| zone.answer().chars())
        .collect();
    for neighbour in neighbours(target, 8) {
        if tiles.len() >= 8 {
            break;
        }
        if let Some(node) = crate::dictionary::kanji_structure::kanji_structure(neighbour) {
            let leaves: Vec<char> = subtree_leaves(node)
                .iter()
                .flat_map(|t| t.chars())
                .collect();
            for leaf in leaves {
                if tiles.len() >= 8 {
                    break;
                }
                // Rare stroke-only glyphs outside the dictionary often
                // miss the bundled font subsets and render as tofu;
                // distractors stay within dictionary characters.
                if !tiles.contains(&leaf) && get_kanji_info(&leaf.to_string()).is_ok() {
                    tiles.push(leaf);
                }
            }
        }
    }
    tiles.shuffle(rng);

    let mut readings: Vec<String> = info.kun_readings().to_vec();
    readings.extend(info.on_readings().iter().cloned());
    readings.truncate(3);

    Ok(LessonCardView::KanjiWriting(KanjiWritingCard::new(
        original_card,
        info.description(lang),
        readings.join(" · "),
        *root_layout,
        zones,
        tiles,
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
