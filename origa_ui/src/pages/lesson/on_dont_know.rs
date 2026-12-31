use super::lesson_state::{LessonState, TriadKind, triad_kind};
use leptos::prelude::*;
use origa::domain::Rating;

pub fn create_on_dont_know(lesson_state: RwSignal<LessonState>) -> Callback<()> {
    Callback::new(move |_: ()| {
        lesson_state.update(|state| {
            state.dont_know_selected = true;
            state.selected_quiz_option = None;
            state.selected_yesno_answer = None;
            state.showing_answer = true;
        });

        // Pure-manual advance (ADR-051): all branches converge on
        // waiting_for_next, regardless of card type. The previous 1500ms
        // timer branch was the source of the "stuck on the answer window"
        // complaint.
        // Kanji triad (uwuwu #3447): «не знаю» on a middle step only
        // marks the group wrong; the rating lands on the last step.
        let kind = triad_kind(
            &lesson_state.get_untracked(),
            lesson_state.get_untracked().current_index,
        );
        lesson_state.update(|state| {
            state.waiting_for_next = true;
            // Accepted decision (uwuwu#3102): «не знаю» is the user's own
            // rating, not a rule that derives a rating from an answer.
            match kind {
                TriadKind::Step => {
                    state.triad_wrong = true;
                    state.pending_rating = None;
                },
                _ => {
                    state.triad_wrong = true;
                    state.pending_rating = Some(Rating::Again);
                },
            }
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::{
        Card, LessonCard, LessonCardView, PhraseCard, QuizCard, QuizMode, QuizOption,
    };
    use ulid::Ulid;

    fn phrase_card() -> Card {
        Card::Phrase(PhraseCard::new(Ulid::new()))
    }

    fn quiz_lesson_card(card: Card, mode: QuizMode) -> LessonCard {
        let options = vec![
            QuizOption::new_simple("a".to_string(), true),
            QuizOption::new_simple("b".to_string(), false),
        ];
        let quiz = QuizCard::new(card, options, mode);
        LessonCard::new(Ulid::new(), LessonCardView::Quiz(quiz), false)
    }

    fn setup_state(card: LessonCard) -> RwSignal<LessonState> {
        let slot_id = Ulid::new();
        let mut cards = std::collections::HashMap::new();
        cards.insert(slot_id, card);
        let state = LessonState {
            card_ids: vec![slot_id],
            cards,
            ..LessonState::default()
        };
        RwSignal::new(state)
    }

    // «Не знаю» sets waiting_for_next synchronously — no spawn_local on
    // this path.
    #[test]
    fn dont_know_for_phrase_sets_waiting_for_next_synchronously() {
        let state = Owner::new().with(|| {
            let card = quiz_lesson_card(phrase_card(), QuizMode::Single);
            let lesson_state = setup_state(card);
            let on_dont_know = create_on_dont_know(lesson_state);

            on_dont_know.run(());
            lesson_state.get()
        });

        assert!(state.showing_answer);
        assert!(state.dont_know_selected);
        assert!(
            state.waiting_for_next,
            "phrase branch must set waiting_for_next"
        );
        assert_eq!(state.pending_rating, Some(Rating::Again));
    }
}
