use super::lesson_state::{LessonState, TriadKind, triad_kind};
use leptos::prelude::*;
use origa::domain::{LessonCardView, Rating};

/// Constructor check (uwuwu #3447, US-4): the domain judges the placement;
/// inside the kanji triad the result folds into the single review rating
/// (middle steps only set the group flag).
pub fn create_on_constructor_check(
    lesson_state: RwSignal<LessonState>,
) -> Callback<Vec<Vec<char>>> {
    let Some(is_disposed) = use_context::<StoredValue<()>>() else {
        return Callback::new(move |_: Vec<Vec<char>>| {});
    };

    Callback::new(move |placed: Vec<Vec<char>>| {
        if is_disposed.is_disposed() {
            return;
        }
        let Some(&card_id) = lesson_state
            .get()
            .card_ids
            .get(lesson_state.get().current_index)
        else {
            return;
        };
        let state_snapshot = lesson_state.get();
        let Some(lesson_card) = state_snapshot.cards.get(&card_id) else {
            return;
        };
        let LessonCardView::KanjiWriting(writing) = lesson_card.view() else {
            return;
        };
        let correct = writing.is_correct(&placed);
        let kind = triad_kind(&state_snapshot, state_snapshot.current_index);

        lesson_state.update(|state| {
            state.showing_answer = true;
            state.waiting_for_next = true;
            match kind {
                TriadKind::Step => {
                    state.triad_wrong |= !correct;
                    state.pending_rating = None;
                },
                TriadKind::Last => {
                    state.triad_wrong |= !correct;
                    state.pending_rating = Some(Rating::from_outcome(!state.triad_wrong));
                },
                TriadKind::Single => {
                    state.pending_rating = Some(Rating::from_outcome(correct));
                },
            }
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::dictionary::kanji_structure::Layout;
    use origa::domain::{Card, ConstructorZone, KanjiWritingCard, LessonCard, LessonCardView};
    use ulid::Ulid;

    fn writing_card() -> LessonCard {
        // The inner card is never read by the handler; a vocabulary card
        // stands in for the kanji card (its constructor needs the
        // dictionary, absent in this unit test).
        let kanji: Card = serde_json::from_str(
            r#"{"Vocabulary":{"word":{"text":"test"},"reverse_side":null,"pos":null}}"#,
        )
        .expect("deserialize stand-in card");
        let writing = KanjiWritingCard::new(
            kanji,
            "язык".to_string(),
            "ゴ".to_string(),
            Layout::LeftRight,
            vec![
                ConstructorZone::new(
                    0,
                    Layout::LeftRight,
                    vec!["言".to_string()],
                    "言".to_string(),
                ),
                ConstructorZone::new(
                    1,
                    Layout::LeftRight,
                    vec!["吾".to_string()],
                    "吾".to_string(),
                ),
            ],
            vec!['言', '吾'],
        );
        LessonCard::new(Ulid::new(), LessonCardView::KanjiWriting(writing), false)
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

    #[test]
    fn correct_placement_rates_good_and_shows_the_answer() {
        let state = Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let lesson_state = setup_state(writing_card());
            let on_check = create_on_constructor_check(lesson_state);

            on_check.run(vec![vec!['言'], vec!['吾']]);
            lesson_state.get()
        });

        assert!(state.showing_answer);
        assert!(state.waiting_for_next);
        assert_eq!(state.pending_rating, Some(Rating::Good));
    }

    #[test]
    fn wrong_placement_rates_again() {
        let state = Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let lesson_state = setup_state(writing_card());
            let on_check = create_on_constructor_check(lesson_state);

            on_check.run(vec![vec!['吾'], vec!['言']]);
            lesson_state.get()
        });

        assert_eq!(state.pending_rating, Some(Rating::Again));
    }
}
