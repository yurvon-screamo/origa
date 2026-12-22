use origa::domain::{MultiQuizResult, QuizOption};
use std::collections::HashSet;

use super::quiz_result::QuizResult;

/// The result mark of one quiz option, drawn inside the card body once
/// the answer is submitted: the options grid stays mounted and every
/// tile carries its mark (uwuwu#2994 — the verdict strip below the card
/// is gone, the body alone tells the outcome).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OptionMark {
    /// The right answer — success accent + ✓.
    Correct,
    /// Picked and wrong — error accent + ✕ + strikethrough.
    Wrong,
    /// Right, but not picked (multi quizzes) — ✓ with a dashed border.
    Missed,
    /// Not part of the outcome — dimmed.
    Dimmed,
}

impl OptionMark {
    /// CSS class of a tile carrying this mark.
    pub(crate) fn class(self) -> &'static str {
        match self {
            OptionMark::Correct => "quiz-option-correct",
            OptionMark::Wrong => "quiz-option-wrong quiz-option-struck",
            OptionMark::Missed => "quiz-option-correct quiz-option-missed",
            OptionMark::Dimmed => "quiz-option-dimmed",
        }
    }
}

/// Marks of a single-choice quiz. `None` until the answer is submitted.
pub(crate) fn single_marks(
    result: QuizResult,
    options: &[QuizOption],
    selected: Option<usize>,
) -> Option<Vec<OptionMark>> {
    single_verdict(result)?;
    Some(match result {
        QuizResult::Correct => options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                if Some(index) == selected {
                    debug_assert!(option.is_correct());
                    OptionMark::Correct
                } else {
                    OptionMark::Dimmed
                }
            })
            .collect(),
        QuizResult::Incorrect => options
            .iter()
            .enumerate()
            .map(|(index, option)| mark_single_tile(option.is_correct(), Some(index) == selected))
            .collect(),
        QuizResult::DontKnow => options
            .iter()
            .map(|option| mark_single_tile(option.is_correct(), false))
            .collect(),
        _ => Vec::new(),
    })
}

fn mark_single_tile(is_correct: bool, is_selected: bool) -> OptionMark {
    match (is_correct, is_selected) {
        (true, _) => OptionMark::Correct,
        (false, true) => OptionMark::Wrong,
        (false, false) => OptionMark::Dimmed,
    }
}

/// Marks of a multi-choice quiz: picked-correct ✓, missed-correct ✓ with
/// a dashed border, extra picks struck, the rest dimmed. «Не знаю»
/// reveals every correct option. `None` until the quiz is submitted.
/// The marks do not depend on the lenient grading flag (#822): that
/// flag decides the pass/fail of the rating, the body shows the picks.
pub(crate) fn multi_marks(
    dont_know: bool,
    multi_result: Option<&MultiQuizResult>,
    options: &[QuizOption],
    selected: &HashSet<usize>,
) -> Option<Vec<OptionMark>> {
    if !dont_know && multi_result.is_none() {
        return None;
    }
    Some(
        options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                if option.is_correct() && (dont_know || selected.contains(&index)) {
                    OptionMark::Correct
                } else if option.is_correct() {
                    OptionMark::Missed
                } else if !dont_know && selected.contains(&index) {
                    OptionMark::Wrong
                } else {
                    OptionMark::Dimmed
                }
            })
            .collect(),
    )
}

/// A submitted single-choice quiz (correct / wrong / «не знаю»); `None`
/// while unanswered.
fn single_verdict(result: QuizResult) -> Option<()> {
    match result {
        QuizResult::Correct | QuizResult::Incorrect | QuizResult::DontKnow => Some(()),
        _ => None,
    }
}

/// Whether a yes/no result states the right answer in the card body.
/// The pick is never echoed: the ✓/✕ on the statement already tells
/// whether the claim is true, so only a miss and «не знаю» name the
/// right Да/Нет.
pub(crate) fn yesno_reveals_answer(result: QuizResult) -> bool {
    matches!(result, QuizResult::Incorrect | QuizResult::DontKnow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<QuizOption> {
        vec![
            QuizOption::new_simple("シツ".to_string(), true),
            QuizOption::new_simple("むろ".to_string(), true),
            QuizOption::new_simple("ギュウ".to_string(), false),
        ]
    }

    /// A single-choice quiz: option 0 is the right answer.
    fn single_opts() -> Vec<QuizOption> {
        vec![
            QuizOption::new_simple("シツ".to_string(), true),
            QuizOption::new_simple("むろ".to_string(), false),
            QuizOption::new_simple("ギュウ".to_string(), false),
        ]
    }

    fn multi(missed: Vec<usize>, wrong: Vec<usize>) -> MultiQuizResult {
        let is_perfect = missed.is_empty() && wrong.is_empty();
        MultiQuizResult {
            correct_selections: vec![0],
            missed,
            wrong_selections: wrong,
            is_perfect,
        }
    }

    fn selection(indexes: &[usize]) -> HashSet<usize> {
        indexes.iter().copied().collect()
    }

    const C: OptionMark = OptionMark::Correct;
    const W: OptionMark = OptionMark::Wrong;
    const M: OptionMark = OptionMark::Missed;
    const D: OptionMark = OptionMark::Dimmed;

    #[test]
    fn single_unanswered_has_no_marks() {
        assert_eq!(
            single_marks(QuizResult::None, &single_opts(), Some(0)),
            None
        );
    }

    #[test]
    fn single_incorrect_marks_the_pick_and_the_answer() {
        let marks = single_marks(QuizResult::Incorrect, &single_opts(), Some(2)).unwrap();
        assert_eq!(marks, vec![C, D, W]);
    }

    #[test]
    fn single_correct_marks_the_pick_and_dims_the_rest() {
        let marks = single_marks(QuizResult::Correct, &single_opts(), Some(0)).unwrap();
        assert_eq!(marks, vec![C, D, D]);
    }

    #[test]
    fn single_dont_know_reveals_the_answer_without_a_strike() {
        let marks = single_marks(QuizResult::DontKnow, &single_opts(), None).unwrap();
        assert_eq!(marks, vec![C, D, D]);
        assert!(!marks.contains(&W), "nothing is struck on «не знаю»");
    }

    #[test]
    fn multi_unanswered_has_no_marks() {
        assert_eq!(multi_marks(false, None, &opts(), &selection(&[0])), None);
    }

    #[test]
    fn multi_marks_selected_missed_then_extra_tiles() {
        let marks = multi_marks(
            false,
            Some(&multi(vec![1], vec![2])),
            &opts(),
            &selection(&[0, 2]),
        )
        .unwrap();
        assert_eq!(marks, vec![C, M, W]);
    }

    #[test]
    fn multi_lenient_pass_and_partial_mark_the_same_picks() {
        let result = multi(vec![1], vec![]);
        let selected = selection(&[0]);
        let lenient = multi_marks(false, Some(&result), &opts(), &selected);
        assert_eq!(lenient, Some(vec![C, M, D]));
        assert_eq!(multi_marks(false, None, &opts(), &selected), None);
    }

    #[test]
    fn multi_perfect_marks_every_pick() {
        // One correct option, picked: nothing missed, nothing extra.
        let options = [QuizOption::new_simple("a".to_string(), true)];
        let marks = multi_marks(
            false,
            Some(&multi(vec![], vec![])),
            &options,
            &selection(&[0]),
        )
        .unwrap();
        assert_eq!(marks, vec![C]);
    }

    #[test]
    fn multi_dont_know_reveals_every_correct_option() {
        let marks = multi_marks(true, None, &opts(), &selection(&[2])).unwrap();
        assert_eq!(marks, vec![C, C, D]);
    }

    #[test]
    fn marks_map_to_tile_classes() {
        assert_eq!(OptionMark::Correct.class(), "quiz-option-correct");
        assert_eq!(
            OptionMark::Wrong.class(),
            "quiz-option-wrong quiz-option-struck"
        );
        assert_eq!(
            OptionMark::Missed.class(),
            "quiz-option-correct quiz-option-missed"
        );
        assert_eq!(OptionMark::Dimmed.class(), "quiz-option-dimmed");
    }

    #[test]
    fn yesno_names_the_answer_on_a_miss_or_dont_know_only() {
        assert!(!yesno_reveals_answer(QuizResult::Correct));
        assert!(yesno_reveals_answer(QuizResult::Incorrect));
        assert!(yesno_reveals_answer(QuizResult::DontKnow));
        assert!(!yesno_reveals_answer(QuizResult::None));
    }
}
