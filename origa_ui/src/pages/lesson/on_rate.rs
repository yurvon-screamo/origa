use super::lesson_state::LessonContext;
use crate::core::haptics;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::{CardType, LessonCard, RateMode, Rating};
use origa::use_cases::RateCardWithPhraseSeedingUseCase;
use tracing::warn;
use ulid::Ulid;

/// Advances the lesson by one slot; returns `true` when the slot was
/// the last one. The slot adds its cards to `review_count`
/// (uwuwu#2995): a counter pack is one card, an example premiere adds
/// none (#528 v3) — so the final «Пройдено» equals the bar's final
/// figure, both in cards.
fn apply_lesson_advance(state: &mut super::lesson_state::LessonState) -> bool {
    let next_index = state.current_index + 1;
    let total = state.card_ids.len();

    let kind = super::lesson_state::triad_kind(state, state.current_index);
    let steps = super::lesson_progress::slot_card_count_at(state, state.current_index);
    if kind != super::lesson_state::TriadKind::Step {
        state.triad_outcomes.clear();
    }
    state.review_count += steps;
    state.waiting_for_next = false;
    state.pending_rating = None;

    if next_index >= total {
        return true;
    }
    state.current_index = next_index;
    state.showing_answer = false;
    state.selected_quiz_option = None;
    state.selected_yesno_answer = None;
    state.dont_know_selected = false;
    false
}

pub(crate) fn advance_lesson_state(
    lesson_state: RwSignal<super::lesson_state::LessonState>,
    is_completed: RwSignal<bool>,
) {
    lesson_state.update(|state| {
        if apply_lesson_advance(state) {
            is_completed.set(true);
        }
    });
}

/// #528: advance the lesson WITHOUT any FSRS rating — the example-recall
/// self-assessment is a training signal only (see issue #528). The counter
/// pack uses the same contract: bindings carry their own SRS memory, a
/// pack completion must not rate the suffix's semantic card.
pub fn create_rating_free_advance_callback(
    lesson_state: RwSignal<super::lesson_state::LessonState>,
    is_completed: RwSignal<bool>,
) -> Callback<()> {
    let Some(is_disposed) = use_context::<StoredValue<()>>() else {
        return Callback::new(move |_| {});
    };

    Callback::new(move |_: ()| {
        if is_disposed.is_disposed() {
            return;
        }
        advance_lesson_state(lesson_state, is_completed);
    })
}

pub fn create_on_rate_callback(
    lesson_state: RwSignal<super::lesson_state::LessonState>,
    lesson_ctx: LessonContext,
    is_rating: RwSignal<Option<Ulid>>,
) -> Callback<Rating> {
    let Some(is_disposed) = use_context::<StoredValue<()>>() else {
        return Callback::new(move |_: Rating| {});
    };

    Callback::new(move |rating: Rating| {
        // Fire haptic feedback immediately on the synchronous call stack so
        // the user feels it at the moment of contact, before the async rating
        // persistence begins. No-op on desktop and in plain browsers.
        haptics::rating_feedback(rating);

        let state = lesson_state.get_untracked();

        let Some(slot_id) = state.card_ids.get(state.current_index) else {
            return;
        };

        let slot_id = *slot_id;
        is_rating.set(Some(slot_id));

        let lesson_card = state.cards.get(&slot_id);
        let real_card_id = lesson_card.map(|lc| lc.card_id());
        let rate_mode = lesson_card
            .map(LessonCard::rate_mode)
            .unwrap_or(RateMode::StandardLesson);
        let grammar_rule_id = lesson_card
            .and_then(LessonCard::grammar_info)
            .and_then(|g| g.rule_id());
        // Known from the presented card, without reading the deck: the
        // phrase step exits before any repository read for non-vocabulary
        // cards (uwuwu#3104 review, Common 1).
        let card_type = lesson_card
            .map(|lc| CardType::from(lc.card()))
            .unwrap_or(CardType::Vocabulary);

        let Some(real_card_id) = real_card_id else {
            return;
        };

        let repo = lesson_ctx.repository.clone();
        let lesson_state = lesson_state;
        let is_completed = lesson_ctx.is_completed;
        let is_rating = is_rating;

        spawn_local(async move {
            // One use case: the rating is saved first, then ready phrase
            // cards (uwuwu#3104, UC-3104-3). Its `Err` is the rating error;
            // phrase failures are logged inside it.
            let use_case = RateCardWithPhraseSeedingUseCase::new(&repo);

            if let Err(e) = use_case
                .execute(real_card_id, card_type, rate_mode, rating, grammar_rule_id)
                .await
            {
                warn!(error = ?e, "Failed to rate card");
            }

            if is_disposed.is_disposed() {
                return;
            }

            advance_lesson_state(lesson_state, is_completed);
            is_rating.set(None);
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::{Card, LessonCardView};
    fn slot(id: Ulid, view: LessonCardView) -> LessonCard {
        LessonCard::new(id, view, false)
    }

    fn vocab_view(word: &str) -> LessonCardView {
        let card: Card = serde_json::from_str(&format!(
            r#"{{"Vocabulary":{{"word":{{"text":"{word}"}},"reverse_side":null,"pos":null}}}}"#
        ))
        .expect("deserialize vocab card fixture");
        LessonCardView::Normal(card)
    }

    /// Тождество (uwuwu#2995): на завершённом уроке «Пройдено» равно
    /// финалу подписи бара, и обе цифры считают разные карты урока —
    /// пачка счётчика одна карта, премьера примера ноль.
    #[test]
    fn completed_lesson_review_count_equals_bar_total() {
        use origa::domain::{CounterBindingItem, CounterCard, ExampleCard};
        use std::collections::HashMap;

        let pack_card = Card::Counter(CounterCard::new("本"));
        let items: Vec<_> = (1..=3).map(CounterBindingItem::new).collect();
        let slots = vec![
            slot(Ulid::new(), vocab_view("слово")),
            slot(
                Ulid::new(),
                LessonCardView::Example {
                    card: Card::Example(ExampleCard::new("猫", 1)),
                    sentence_id: 1,
                    start: 0,
                    end: 1,
                    premiere: true,
                    audio: false,
                },
            ),
            slot(
                Ulid::new(),
                LessonCardView::CounterBindings {
                    card: pack_card,
                    items,
                },
            ),
            slot(Ulid::new(), vocab_view("ещё")),
        ];
        let card_ids: Vec<_> = slots.iter().map(|c| c.card_id()).collect();
        let cards: HashMap<_, _> = slots.into_iter().map(|c| (c.card_id(), c)).collect();
        let mut state = super::super::lesson_state::LessonState {
            cards,
            card_ids,
            core_count: 4,
            ..Default::default()
        };

        let (_, total, _) = super::super::lesson_progress::display_progress(&state);
        let mut completed = false;
        for _ in 0..4 {
            completed = apply_lesson_advance(&mut state);
        }

        assert!(completed, "the fourth advance finishes the lesson");
        assert_eq!(
            state.review_count, 3,
            "word 1 + premiere 0 + pack 1 + word 1, in cards"
        );
        assert_eq!(state.review_count, total, "«Пройдено» equals the bar total");
    }

    /// Zero-кейс плана: урок из одной премьеры завершается с нулём —
    /// отзыва zero-guard отсекает как пустую сессию.
    #[test]
    fn premiere_only_lesson_completes_with_zero_review_count() {
        use origa::domain::ExampleCard;
        use std::collections::HashMap;

        let premiere = slot(
            Ulid::new(),
            LessonCardView::Example {
                card: Card::Example(ExampleCard::new("猫", 1)),
                sentence_id: 1,
                start: 0,
                end: 1,
                premiere: true,
                audio: false,
            },
        );
        let id = premiere.card_id();
        let mut state = super::super::lesson_state::LessonState {
            cards: HashMap::from([(id, premiere)]),
            card_ids: vec![id],
            core_count: 1,
            ..Default::default()
        };

        assert!(apply_lesson_advance(&mut state));
        assert_eq!(state.review_count, 0);
    }

    fn triad_meaning_card(shared: Ulid) -> LessonCard {
        use origa::domain::{KanjiMeaningCard, QuizCard, QuizMode, QuizOption};
        let vocab: Card = serde_json::from_str(
            r#"{"Vocabulary":{"word":{"text":"test"},"reverse_side":null,"pos":null}}"#,
        )
        .expect("deserialize stand-in card");
        LessonCard::new(
            shared,
            LessonCardView::KanjiMeaning(KanjiMeaningCard::new(
                vocab.clone(),
                QuizCard::new(
                    vocab,
                    vec![QuizOption::new_simple("a".to_string(), true)],
                    QuizMode::Single,
                ),
                Vec::new(),
            )),
            false,
        )
    }

    /// uwuwu#3501: advancing off a middle step keeps the group's
    /// outcomes; advancing off the last step (and off a single card)
    /// clears them, so the next group starts empty.
    #[test]
    fn advance_clears_triad_outcomes_only_when_the_group_ends() {
        use std::collections::HashMap;

        let shared = Ulid::new();
        let slot_meaning = Ulid::new();
        let slot_reading = Ulid::new();
        let mut state = super::super::lesson_state::LessonState {
            cards: HashMap::from([
                (slot_meaning, triad_meaning_card(shared)),
                (slot_reading, triad_meaning_card(shared)),
            ]),
            card_ids: vec![slot_meaning, slot_reading],
            current_index: 0,
            triad_outcomes: vec![true],
            core_count: 1,
            ..Default::default()
        };

        assert!(!apply_lesson_advance(&mut state), "middle step advances");
        assert_eq!(
            state.triad_outcomes,
            vec![true],
            "rating-free advance of a middle step keeps the outcomes"
        );

        state.triad_outcomes.push(false);
        assert!(apply_lesson_advance(&mut state), "last step finishes");
        assert!(
            state.triad_outcomes.is_empty(),
            "advancing off the last step clears the group outcomes"
        );

        let single = slot(Ulid::new(), vocab_view("слово"));
        let single_id = single.card_id();
        let mut single_state = super::super::lesson_state::LessonState {
            cards: HashMap::from([(single_id, single)]),
            card_ids: vec![single_id],
            triad_outcomes: vec![true, false],
            core_count: 1,
            ..Default::default()
        };

        assert!(apply_lesson_advance(&mut single_state));
        assert!(
            single_state.triad_outcomes.is_empty(),
            "advancing off a single card clears the outcomes"
        );
    }
}
