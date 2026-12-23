use super::lesson_state::LessonContext;
use crate::core::haptics;
use crate::hooks::phrase_checker;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::{Card, CardType, LessonCard, RateMode, Rating};
use origa::traits::UserRepository;
use origa::use_cases::{CreatePhraseCardUseCase, RateCardWithSideEffectsUseCase};
use tracing::warn;
use ulid::Ulid;

fn determine_rate_mode(card: &LessonCard) -> RateMode {
    if CardType::from(card.card()) == CardType::Phrase {
        return RateMode::PhraseReview;
    }
    if card.is_short_term() {
        return RateMode::ShortTerm;
    }
    match CardType::from(card.card()) {
        CardType::Grammar => RateMode::GrammarReview,
        CardType::Kanji => RateMode::KanjiReview,
        // Phrase cards are intercepted by the early return above. Counter
        // cards rate as the classic know/don't-know semantic review.
        _ => RateMode::StandardLesson,
    }
}

fn extract_grammar_rule_id(card: &LessonCard) -> Option<Ulid> {
    match card.view() {
        origa::domain::LessonCardView::GrammarMutated { grammar_info, .. } => {
            grammar_info.rule_id()
        },
        origa::domain::LessonCardView::GrammarQuiz(gq) => gq.grammar_info().rule_id(),
        _ => None,
    }
}

async fn check_and_create_ready_phrases<R: UserRepository>(
    card_id: Ulid,
    card_type: CardType,
    repo: &R,
    rating: Rating,
) {
    // Early exit before the repo round-trip: phrase creation only applies to
    // vocabulary cards rated Good/Easy. Skipping the get_current_user() call
    // for Kanji/Grammar/Phrase cards eliminates a redundant IndexedDB read on
    // every rating, which was the primary source of the "slow kanji advance"
    // symptom — the async chain waited on this fetch before advancing.
    if rating == Rating::Again || card_type != CardType::Vocabulary {
        return;
    }

    let Some(user) = repo.get_current_user().await.ok().flatten() else {
        return;
    };

    let Some(sc) = user.knowledge_set().study_cards().get(&card_id) else {
        return;
    };

    let Card::Vocabulary(vocab) = sc.card() else {
        return;
    };

    let word = vocab.word().text().to_string();
    let ready_phrases =
        phrase_checker::find_ready_phrases(&word, user.knowledge_set().study_cards());

    if !ready_phrases.is_empty() {
        let create_phrase_use_case = CreatePhraseCardUseCase::new(repo);
        if let Err(e) = create_phrase_use_case.execute(ready_phrases).await {
            warn!(error = ?e, "Failed to create phrase cards");
        }
    }
}

/// Advances the lesson by one slot; returns `true` when the slot was
/// the last one. The slot adds its cards to `review_count`
/// (uwuwu#2995): a counter pack is one card, an example premiere adds
/// none (#528 v3) — so the final «Пройдено» equals the bar's final
/// figure, both in cards.
fn apply_lesson_advance(state: &mut super::lesson_state::LessonState) -> bool {
    let next_index = state.current_index + 1;
    let total = state.card_ids.len();

    let steps = state
        .card_ids
        .get(state.current_index)
        .and_then(|id| state.cards.get(id))
        .map(|card| super::lesson_progress::slot_card_count(card.view()))
        .unwrap_or(1);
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
    state.selected_quiz_options.clear();
    state.multi_quiz_submitted = false;
    state.multi_result = None;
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
            .map(determine_rate_mode)
            .unwrap_or(RateMode::StandardLesson);
        let grammar_rule_id = lesson_card.and_then(extract_grammar_rule_id);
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
            let use_case = RateCardWithSideEffectsUseCase::new(&repo);

            if let Err(e) = use_case
                .execute(real_card_id, rate_mode, rating, grammar_rule_id)
                .await
            {
                warn!(error = ?e, "Failed to rate card");
            }

            check_and_create_ready_phrases(real_card_id, card_type, &repo, rating).await;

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
    use super::determine_rate_mode;
    use origa::domain::{CounterCard, LessonCard, RateMode};

    fn counter_lesson_card() -> LessonCard {
        origa::dictionary::counters::init_minimal_counters();
        let counter = CounterCard::new("本");
        LessonCard::new(
            ulid::Ulid::new(),
            LessonCardView::Normal(origa::domain::Card::Counter(counter)),
            false,
        )
    }

    /// Семантический показ счётного суффикса рейтится StandardLesson —
    /// effective_mode пробрасывает Counter без ремапа, как и вокаб.
    #[test]
    fn counter_semantic_showing_rates_in_standard_lesson() {
        let card = counter_lesson_card();
        assert_eq!(determine_rate_mode(&card), RateMode::StandardLesson);
    }

    use super::*;
    use origa::domain::{LessonCardView, PhraseCard};

    fn phrase_lesson_card(is_short_term: bool) -> LessonCard {
        let card = Card::Phrase(PhraseCard::new(Ulid::new()));
        LessonCard::new(Ulid::new(), LessonCardView::Normal(card), is_short_term)
    }

    // `VocabularyCard::new` is `#[cfg(test)] pub(crate)` in the `origa` crate,
    // so it cannot be reached from `origa_ui` tests (different crate, even with
    // `cfg(test)`). We therefore round-trip a vocab card through its public
    // serde representation. This is intentionally fragile: any change to the
    // `VocabularyCard` serialization shape will break this helper loudly, which
    // is preferable to a silent mismatch between the test fixture and prod data.
    fn vocab_lesson_card(is_short_term: bool) -> LessonCard {
        let card: Card = serde_json::from_str(
            r#"{"Vocabulary":{"word":{"text":"test"},"reverse_side":null,"pos":null}}"#,
        )
        .expect("deserialize vocab card");
        LessonCard::new(Ulid::new(), LessonCardView::Normal(card), is_short_term)
    }

    // A phrase card placed inside the core section (index < core_count) must
    // still be reviewed as a phrase now that the mode is derived from card
    // type rather than the positional threshold.
    #[test]
    fn determine_rate_mode_phrase_at_core_position() {
        let card = phrase_lesson_card(false);
        assert_eq!(determine_rate_mode(&card), RateMode::PhraseReview);
    }

    // A vocab card placed past the core boundary must NOT be treated as a
    // phrase review; it falls through to the standard / short-term branches.
    #[test]
    fn determine_rate_mode_vocab_at_phrase_position() {
        let card = vocab_lesson_card(false);
        assert_ne!(determine_rate_mode(&card), RateMode::PhraseReview);
        assert_eq!(determine_rate_mode(&card), RateMode::StandardLesson);
    }

    #[test]
    fn determine_rate_mode_short_term_vocab_uses_short_term() {
        let card = vocab_lesson_card(true);
        assert_eq!(determine_rate_mode(&card), RateMode::ShortTerm);
    }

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
        use origa::domain::{CounterBindingItem, ExampleCard};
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
}
