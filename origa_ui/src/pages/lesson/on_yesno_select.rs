use super::lesson_state::LessonState;
use leptos::prelude::*;
use origa::domain::{LessonCardView, Rating};

pub fn create_on_yesno_select(lesson_state: RwSignal<LessonState>) -> Callback<bool> {
    // Defensive: without a dispose sentinel in context the handler returns a
    // no-op callback. Same pattern as on_quiz_select — see its doc comment.
    if use_context::<StoredValue<()>>().is_none() {
        return Callback::new(move |_: bool| {});
    }

    Callback::new(move |answer: bool| {
        lesson_state.update(|state| {
            state.selected_yesno_answer = Some(answer);
            state.showing_answer = true;
        });

        let state = lesson_state.get();
        let Some(card_id) = state.card_ids.get(state.current_index) else {
            return;
        };
        let Some(lesson_card) = state.cards.get(card_id) else {
            return;
        };
        let LessonCardView::YesNo(yesno) = lesson_card.view() else {
            return;
        };

        let rating = Rating::from_outcome(yesno.check_answer(answer));

        // Pure-manual advance (ADR-051): the user dismisses the feedback card
        // themselves via Space/Enter/click. Replaces the previous 1500ms timer.
        lesson_state.update(|state| {
            state.waiting_for_next = true;
            state.pending_rating = Some(rating);
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::{
        Card, LessonCard, LessonCardView, PhraseCard, Question, Rating, VocabularyCard, YesNoCard,
    };
    use ulid::Ulid;

    fn yesno_lesson_card(is_correct: bool) -> LessonCard {
        let vocab = VocabularyCard::new_with_pos(
            Question::new("cat".to_string()).unwrap(),
            None,
            Some(Question::new("ねこ".to_string()).unwrap()),
        );
        let yesno = YesNoCard::new(
            Card::Vocabulary(vocab),
            "ねこ".to_string(),
            "ねこです。".to_string(),
            is_correct,
        );
        LessonCard::new(Ulid::new(), LessonCardView::YesNo(yesno), false)
    }

    fn run(card: LessonCard, answer: bool) -> LessonState {
        Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let slot_id = Ulid::new();
            let mut cards = std::collections::HashMap::new();
            cards.insert(slot_id, card);
            let lesson_state = RwSignal::new(LessonState {
                card_ids: vec![slot_id],
                cards,
                ..LessonState::default()
            });
            let on_select = create_on_yesno_select(lesson_state);

            on_select.run(answer);
            lesson_state.get()
        })
    }

    #[test]
    fn yesno_yes_on_true_statement_rates_good() {
        let state = run(yesno_lesson_card(true), true);
        assert_eq!(state.selected_yesno_answer, Some(true));
        assert!(state.showing_answer);
        assert!(state.waiting_for_next);
        assert_eq!(state.pending_rating, Some(Rating::Good));
    }

    #[test]
    fn yesno_no_on_true_statement_rates_again() {
        let state = run(yesno_lesson_card(true), false);
        assert_eq!(state.selected_yesno_answer, Some(false));
        assert!(state.waiting_for_next);
        assert_eq!(state.pending_rating, Some(Rating::Again));
    }

    #[test]
    fn yesno_yes_on_false_statement_rates_again() {
        let state = run(yesno_lesson_card(false), true);
        assert!(state.waiting_for_next);
        assert_eq!(state.pending_rating, Some(Rating::Again));
    }

    #[test]
    fn yesno_select_on_other_view_sets_no_rating() {
        let card = LessonCard::new(
            Ulid::new(),
            LessonCardView::Normal(Card::Phrase(PhraseCard::new(Ulid::new()))),
            false,
        );
        let state = run(card, true);
        assert!(!state.waiting_for_next);
        assert_eq!(state.pending_rating, None);
    }
}
