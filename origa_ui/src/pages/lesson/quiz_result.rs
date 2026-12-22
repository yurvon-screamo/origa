use super::yesno_card_view::YesNoResult;

/// Outcome of a submitted single-choice quiz (the yes/no quiz maps onto
/// the same variants). The multi quiz does not use this enum: its
/// result body is the marked options grid (`quiz_ledger::multi_marks`),
/// its pass/fail is the rating pipeline's job.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum QuizResult {
    #[default]
    None,
    Correct,
    Incorrect,
    DontKnow,
}

impl From<YesNoResult> for QuizResult {
    fn from(value: YesNoResult) -> Self {
        match value {
            YesNoResult::None => QuizResult::None,
            YesNoResult::Correct => QuizResult::Correct,
            YesNoResult::Incorrect => QuizResult::Incorrect,
            YesNoResult::DontKnow => QuizResult::DontKnow,
        }
    }
}
