use origa::domain::QuizOption;

use super::quiz_result::QuizResult;

/// The outcome of one quiz option once the answer is submitted
/// (uwuwu#2994 — the verdict strip below the card is gone). Pure data:
/// the views draw `Wrong` as a struck line and `Correct` as an answer
/// line (the latter where the card has no full-card expand); `Dimmed`
/// is not drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OptionMark {
    /// The right answer, picked or revealed.
    Correct,
    /// Picked and wrong — struck through.
    Wrong,
    /// Not part of the outcome — not drawn.
    Dimmed,
}

/// How many options carry the given mark.
pub(crate) fn count_mark(marks: &[OptionMark], mark: OptionMark) -> usize {
    marks.iter().filter(|m| **m == mark).count()
}

/// Marks of a single-choice quiz. `None` until the answer is submitted.
/// On a miss the right answer is `Correct` and the pick is `Wrong`; on
/// «не знаю» the right answer alone is `Correct`.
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

    /// A single-choice quiz: option 0 is the right answer.
    fn single_opts() -> Vec<QuizOption> {
        vec![
            QuizOption::new_simple("シツ".to_string(), true),
            QuizOption::new_simple("むろ".to_string(), false),
            QuizOption::new_simple("ギュウ".to_string(), false),
        ]
    }

    const C: OptionMark = OptionMark::Correct;
    const W: OptionMark = OptionMark::Wrong;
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
    fn yesno_names_the_answer_on_a_miss_or_dont_know_only() {
        assert!(!yesno_reveals_answer(QuizResult::Correct));
        assert!(yesno_reveals_answer(QuizResult::Incorrect));
        assert!(yesno_reveals_answer(QuizResult::DontKnow));
        assert!(!yesno_reveals_answer(QuizResult::None));
    }
}
