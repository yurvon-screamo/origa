//! Правило пересчёта уровня (uwuwu#3164; до этого uwuwu#3104 для JLPT).
//! В чистой форме правило принимает `Option<&StepContent>`: без контента
//! сохранённый прогресс не трогается (LV-3164-8).

#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::domain::{
    Card, NativeLanguage, ProgressCategory, Question, Step, StepContent, User, VocabularyCard,
    recalculate_step_progress,
};

fn user_with_known_card() -> User {
    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    for word in ["食べる", "飲む", "読む"] {
        let vocabulary = VocabularyCard::new_with_pos(
            Question::new(word.to_string()).expect("question"),
            None,
            None,
        );
        let card = Card::Vocabulary(vocabulary);
        let study_card = user.create_card(card).expect("card created");
        user.mark_card_as_known(*study_card.card_id())
            .expect("card marked known");
    }
    user
}

fn content_with_a1_words() -> StepContent {
    let mut content = StepContent::new();
    for word in ["食べる", "飲む", "読む"] {
        content.insert_word(word, Step::A1_1);
    }
    content
}

#[test]
fn without_content_the_progress_is_not_touched() {
    let mut user = user_with_known_card();
    let before = format!("{:?}", user.step_progress());

    let recalculated = recalculate_step_progress(&mut user, None);

    assert!(!recalculated);
    assert_eq!(format!("{:?}", user.step_progress()), before);
}

#[test]
fn with_content_the_progress_is_recalculated() {
    let mut user = user_with_known_card();
    let before = format!("{:?}", user.step_progress());

    let recalculated = recalculate_step_progress(&mut user, Some(&content_with_a1_words()));

    assert!(recalculated);
    assert_ne!(format!("{:?}", user.step_progress()), before);
    assert_eq!(
        user.step_progress().counts(ProgressCategory::Words).learned[Step::A1_1.index()],
        3
    );
}
