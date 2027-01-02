use super::super::super::types::{
    GrammarInfo, GrammarQuizCard, LessonCardView, QuizCard, QuizMode, QuizOption,
};
use super::super::QUIZ_OPTIONS_COUNT;
use super::quiz::answer_display_text;
use crate::dictionary::grammar::get_rule_by_id;
use crate::domain::grammar::apply_format_actions;
use crate::domain::knowledge::KnowledgeSet;
use crate::domain::value_objects::NativeLanguage;
use crate::domain::{
    Card, OrigaError, PartOfSpeech, find_known_vocab_words_for_pos, generate_grammar_distractors,
};
use rand::Rng;
use rand::{prelude::IndexedRandom, seq::SliceRandom};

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
