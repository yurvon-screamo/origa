use super::lesson_state::{LessonState, TriadKind, triad_kind};
use leptos::prelude::*;
use origa::domain::Rating;

pub fn create_on_quiz_select(lesson_state: RwSignal<LessonState>) -> Callback<usize> {
    // Defensive: without a dispose sentinel in context the handler returns a
    // no-op callback. The sentinel pattern is shared across all on_* handlers
    // for consistency with on_rate.rs (which additionally captures and checks
    // `is_disposed` inside its spawn_local — this handler is fully
    // synchronous, so only context existence is checked).
    if use_context::<StoredValue<()>>().is_none() {
        return Callback::new(move |_: usize| {});
    }

    Callback::new(move |option_index: usize| {
        lesson_state.update(|state| {
            state.selected_quiz_option = Some(option_index);
            state.showing_answer = true;
        });

        let Some(&card_id) = lesson_state
            .get()
            .card_ids
            .get(lesson_state.get().current_index)
        else {
            return;
        };

        let snapshot = lesson_state.get();
        if let Some(lesson_card) = snapshot.cards.get(&card_id) {
            if let Some(is_correct) = lesson_card.view().single_choice_correct(option_index) {
                // Kanji triad (uwuwu #3447): only the last step rates;
                // earlier steps record their outcome and advance
                // rating-free; the folding itself is the domain's rule
                // (uwuwu#3501).
                let kind = triad_kind(&snapshot, snapshot.current_index);
                lesson_state.update(|state| {
                    state.waiting_for_next = true;
                    match kind {
                        TriadKind::Step => {
                            state.triad_outcomes.push(is_correct);
                            state.pending_rating = None;
                        },
                        TriadKind::Last => {
                            state.triad_outcomes.push(is_correct);
                            state.pending_rating =
                                Some(Rating::from_triad_outcomes(&state.triad_outcomes));
                        },
                        TriadKind::Single => {
                            state.pending_rating = Some(Rating::from_outcome(is_correct));
                        },
                    }
                });
            }
        }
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

    /// Single-select quiz with 4 options, marking the one at `correct_index`.
    fn quiz_lesson_card(card: Card, correct_index: usize) -> LessonCard {
        let options: Vec<QuizOption> = (0..4)
            .map(|i| {
                QuizOption::new_simple(
                    if i == correct_index {
                        "correct".to_string()
                    } else {
                        "wrong".to_string()
                    },
                    i == correct_index,
                )
            })
            .collect();
        let quiz = QuizCard::new(card, options, QuizMode::Single);
        LessonCard::new(Ulid::new(), LessonCardView::Quiz(quiz), false)
    }

    fn setup_state(card: LessonCard) -> (RwSignal<LessonState>, Ulid) {
        let slot_id = Ulid::new();
        let mut cards = std::collections::HashMap::new();
        cards.insert(slot_id, card);
        let state = LessonState {
            card_ids: vec![slot_id],
            cards,
            ..LessonState::default()
        };
        (RwSignal::new(state), slot_id)
    }

    // Phrase branch sets waiting_for_next synchronously — no spawn_local on
    // this path, so the full post-condition is observable right after run().
    #[test]
    fn quiz_select_for_phrase_marks_showing_answer_and_waits_for_next() {
        let state = Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let card = quiz_lesson_card(phrase_card(), 0);
            let (lesson_state, _) = setup_state(card);
            let on_quiz_select = create_on_quiz_select(lesson_state);

            on_quiz_select.run(0);
            lesson_state.get()
        });

        assert!(state.showing_answer);
        assert_eq!(state.selected_quiz_option, Some(0));
        assert!(
            state.waiting_for_next,
            "phrase branch must set waiting_for_next synchronously"
        );
        assert_eq!(state.pending_rating, Some(Rating::Good));
    }

    #[test]
    fn quiz_select_wrong_option_rates_again() {
        let state = Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let card = quiz_lesson_card(phrase_card(), 0);
            let (lesson_state, _) = setup_state(card);
            let on_quiz_select = create_on_quiz_select(lesson_state);

            on_quiz_select.run(1);
            lesson_state.get()
        });

        assert!(state.showing_answer);
        assert_eq!(state.selected_quiz_option, Some(1));
        assert!(state.waiting_for_next);
        assert_eq!(state.pending_rating, Some(Rating::Again));
    }

    // Non-phrase branch was previously gated by a 1500ms spawn_local timer;
    // pure-manual advance (ADR-051) unified it with the phrase branch. Both
    // branches now set `waiting_for_next` synchronously; only the synchronous
    // prefix is observable from native tests, which is why there is no
    // separate non-phrase characterization test — it would be redundant.

    // Without the dispose sentinel provided in context, the handler is
    // required to early-return a no-op callback.
    #[test]
    fn quiz_select_without_dispose_context_returns_noop_callback() {
        let state = Owner::new().with(|| {
            let card = quiz_lesson_card(phrase_card(), 0);
            let (lesson_state, _) = setup_state(card);
            let on_quiz_select = create_on_quiz_select(lesson_state);

            on_quiz_select.run(0);
            lesson_state.get()
        });

        assert!(!state.showing_answer, "noop callback must not mutate state");
        assert_eq!(state.selected_quiz_option, None);
    }
    fn triad_state(prior_outcomes: Vec<bool>, at_last: bool) -> RwSignal<LessonState> {
        use origa::domain::{KanjiMeaningCard, KanjiWordReadingCard};
        let shared = Ulid::new();
        let vocab: Card = serde_json::from_str(
            r#"{"Vocabulary":{"word":{"text":"test"},"reverse_side":null,"pos":null}}"#,
        )
        .expect("deserialize stand-in card");
        let options: Vec<QuizOption> = (0..2)
            .map(|i| QuizOption::new_simple(format!("opt{i}"), i == 0))
            .collect();
        let meaning = LessonCard::new(
            shared,
            LessonCardView::KanjiMeaning(KanjiMeaningCard::new(
                vocab.clone(),
                QuizCard::new(vocab.clone(), options.clone(), QuizMode::Single),
                Vec::new(),
            )),
            false,
        );
        let reading = LessonCard::new(
            shared,
            LessonCardView::KanjiWordReading(KanjiWordReadingCard::new(
                vocab,
                "相手".to_string(),
                String::new(),
                options,
                0,
                None,
            )),
            false,
        );
        let slot_meaning = Ulid::new();
        let slot_reading = Ulid::new();
        let mut cards = std::collections::HashMap::new();
        cards.insert(slot_meaning, meaning);
        cards.insert(slot_reading, reading);
        RwSignal::new(LessonState {
            card_ids: vec![slot_meaning, slot_reading],
            cards,
            current_index: usize::from(at_last),
            triad_outcomes: prior_outcomes,
            ..LessonState::default()
        })
    }

    /// uwuwu #3447: a wrong middle step records its outcome and no
    /// rating; the last step folds all outcomes into one Again.
    #[test]
    fn triad_middle_wrong_records_outcome_last_step_rates_again() {
        let middle = Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let lesson_state = triad_state(Vec::new(), false);
            let on_quiz_select = create_on_quiz_select(lesson_state);

            on_quiz_select.run(1);
            lesson_state.get()
        });
        assert_eq!(middle.triad_outcomes, vec![false]);
        assert_eq!(middle.pending_rating, None, "middle steps never rate");

        let last = Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let lesson_state = triad_state(vec![false], true);
            let on_quiz_select = create_on_quiz_select(lesson_state);

            on_quiz_select.run(0);
            lesson_state.get()
        });
        assert_eq!(
            last.pending_rating,
            Some(Rating::Again),
            "a correct last step cannot wash out an earlier mistake"
        );
    }

    /// uwuwu #3447: all steps correct — the last step rates Good.
    #[test]
    fn triad_last_all_correct_rates_good() {
        let state = Owner::new().with(|| {
            provide_context(StoredValue::<()>::new(()));
            let lesson_state = triad_state(vec![true], true);
            let on_quiz_select = create_on_quiz_select(lesson_state);

            on_quiz_select.run(0);
            lesson_state.get()
        });
        assert_eq!(state.pending_rating, Some(Rating::Good));
    }
}
