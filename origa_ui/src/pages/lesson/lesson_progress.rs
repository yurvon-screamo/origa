use leptos::prelude::*;
use origa::domain::LessonCardView;

use super::lesson_state::LessonState;

/// Cards a lesson slot contributes to the common counter (uwuwu#2995):
/// the bar and «Пройдено» count distinct cards of the lesson. A counter
/// bindings pack (issue #415) is ONE slot with N per-binding showings —
/// one card, however many bindings it has (an empty pack never reaches
/// a lesson: the view generator degrades it to Normal).
/// Group-aware slot count (uwuwu #3447): a kanji triad is ONE card —
/// only its last step counts, middle steps contribute zero. A triad
/// view standing alone counts one.
pub(super) fn slot_card_count_at(state: &LessonState, index: usize) -> usize {
    let Some(slot_id) = state.card_ids.get(index) else {
        return 1;
    };
    let Some(card) = state.cards.get(slot_id) else {
        return 1;
    };
    match card.view() {
        LessonCardView::KanjiMeaning(_)
        | LessonCardView::KanjiWordReading(_)
        | LessonCardView::KanjiWriting(_) => match super::lesson_state::triad_kind(state, index) {
            super::lesson_state::TriadKind::Step => 0,
            _ => 1,
        },
        view => slot_card_count(view),
    }
}

pub(super) fn slot_card_count(view: &LessonCardView) -> usize {
    match view {
        LessonCardView::CounterBindings { .. } => 1,
        // Премьера примера (#528 v3): первое знакомство — не оценка;
        // бар её не двигает и в знаменатель не включает.
        LessonCardView::Example { premiere: true, .. } => 0,
        _ => 1,
    }
}

/// The header progress in cards: `(current, total, core)`. A pack is one
/// card: the counter grows once, when the pack's slot is reached.
/// Phrases only ever follow `core_count` (the builder appends them;
/// packs are core cards), so the core section simply counts the same
/// cards over its prefix.
pub(super) fn display_progress(state: &LessonState) -> (usize, usize, usize) {
    let total: usize = (0..state.card_ids.len())
        .map(|index| slot_card_count_at(state, index))
        .sum();
    let core: usize = (0..state.card_ids.len())
        .take(state.core_count)
        .map(|index| slot_card_count_at(state, index))
        .sum();
    let current: usize = (0..state.card_ids.len())
        .take(state.current_index)
        .map(|index| slot_card_count_at(state, index))
        .sum();
    (current, total, core)
}

#[component]
pub fn LessonProgress(
    current: Signal<usize>,
    total: Signal<usize>,
    #[prop(optional, into)] core_count: Signal<usize>,
) -> impl IntoView {
    let has_phrases = move || {
        let cc = core_count.get();
        let t = total.get();
        cc > 0 && cc < t
    };

    let label_text = move || {
        let c = current.get();
        let t = total.get();
        let cc = core_count.get();
        if cc > 0 && cc < t {
            let phrase_total = t - cc;
            let core_done = c.min(cc);
            let phrase_done = c.saturating_sub(cc);
            format!("{}/{} + {}/{}", core_done, cc, phrase_done, phrase_total)
        } else {
            format!("{}/{}", c, t)
        }
    };

    let core_fill_width = move || {
        let c = current.get();
        let t = total.get();
        let cc = core_count.get();
        if t == 0 || cc == 0 {
            return 0.0_f64;
        }
        let core_done = (c.min(cc)) as f64;
        let section_ratio = cc as f64 / t as f64;
        (core_done / cc as f64 * section_ratio * 100.0).min(100.0)
    };

    let phrase_fill_width = move || {
        let c = current.get();
        let t = total.get();
        let cc = core_count.get();
        let phrase_total = t.saturating_sub(cc);
        if t == 0 || phrase_total == 0 {
            return 0.0_f64;
        }
        let phrase_done = c.saturating_sub(cc) as f64;
        let section_ratio = phrase_total as f64 / t as f64;
        (phrase_done / phrase_total as f64 * section_ratio * 100.0).min(100.0)
    };

    let divider_position = move || {
        let t = total.get();
        let cc = core_count.get();
        if t == 0 {
            0.0_f64
        } else {
            cc as f64 / t as f64 * 100.0
        }
    };

    let single_fill_width = move || {
        let c = current.get();
        let t = total.get();
        if t == 0 {
            0.0_f64
        } else {
            (c as f64 / t as f64 * 100.0).min(100.0)
        }
    };

    view! {
        <div class="flex items-center gap-2 w-full">
            <Show
                when=has_phrases
                fallback=move || {
                    view! {
                        <div class="flex-1 progress-track-lesson">
                            <div
                                class="progress-fill-core"
                                style=move || format!("width: {}%", single_fill_width() as u32)
                            ></div>
                        </div>
                    }
                }
            >
                <div class="flex-1 progress-container">
                    <div class="progress-track-lesson">
                        <div
                            class="progress-fill-core"
                            style=move || format!("width: {}%", core_fill_width() as u32)
                        ></div>
                        <div
                            class="progress-fill-phrase"
                            style=move || {
                                let divider = divider_position();
                                format!(
                                    "width: {}%; left: {}%",
                                    phrase_fill_width() as u32,
                                    divider as u32,
                                )
                            }
                        ></div>
                    </div>
                    <div
                        class="progress-divider"
                        style=move || format!("left: {}%", divider_position() as u32)
                    ></div>
                </div>
            </Show>

            <span class="font-body text-[10px] shrink-0" data-testid="lesson-progress-text">
                {label_text}
            </span>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::{Card, CounterBindingItem, LessonCard};
    use std::collections::HashMap;
    use ulid::Ulid;

    /// A vocabulary card fixture via serde (the translation dictionary
    /// is not loaded in native tests — `from_known_word` would fail).
    fn normal_slot(word: &str) -> (Ulid, LessonCard) {
        let card: Card = serde_json::from_str(&format!(
            r#"{{"Vocabulary":{{"word":{{"text":"{word}"}},"reverse_side":null,"pos":null}}}}"#
        ))
        .expect("deserialize vocab card fixture");
        let id = Ulid::new();
        (id, LessonCard::new(id, LessonCardView::Normal(card), false))
    }

    fn pack_slot(bindings: u8) -> (Ulid, LessonCard) {
        let items: Vec<_> = (1..=bindings).map(CounterBindingItem::new).collect();
        let card = Card::Counter(origa::domain::CounterCard::new("本"));
        let id = Ulid::new();
        (
            id,
            LessonCard::new(id, LessonCardView::CounterBindings { card, items }, false),
        )
    }

    fn premiere_slot() -> (Ulid, LessonCard) {
        let card = Card::Example(origa::domain::ExampleCard::new("猫", 1));
        let id = Ulid::new();
        (
            id,
            LessonCard::new(
                id,
                LessonCardView::Example {
                    card,
                    sentence_id: 1,
                    start: 0,
                    end: 1,
                    premiere: true,
                    audio: false,
                },
                false,
            ),
        )
    }

    fn state_from(slots: Vec<(Ulid, LessonCard)>, core_count: usize) -> LessonState {
        let cards: HashMap<_, _> = slots.iter().cloned().collect();
        let card_ids: Vec<_> = slots.into_iter().map(|(id, _)| id).collect();
        LessonState {
            cards,
            card_ids,
            core_count,
            ..LessonState::default()
        }
    }

    /// A pack-free lesson: the counter is the number of cards rated so
    /// far — 0 on the first card, every card after it adds one.
    #[test]
    fn pack_free_lesson_counts_rated_cards() {
        let slots: Vec<_> = (0..4).map(|i| normal_slot(&format!("word{i}"))).collect();
        let state = state_from(slots, 4);
        for index in 0..4 {
            let mut s = state.clone();
            s.current_index = index;
            let (current, total, core) = display_progress(&s);
            assert_eq!(current, index);
            assert_eq!(total, 4);
            assert_eq!(core, 4);
        }
    }

    /// One pack slot of 11 bindings is ONE card (uwuwu#2995): the
    /// counter does not move inside the pack and grows by one after it.
    #[test]
    fn pack_counts_as_one_card_in_common_counter() {
        let slots = vec![normal_slot("сначала"), pack_slot(11), normal_slot("потом")];
        let state = state_from(slots, 3);
        let mut mid = state.clone();
        mid.current_index = 1;
        assert_eq!(display_progress(&mid), (1, 3, 3));
        let mut after = state.clone();
        after.current_index = 2;
        assert_eq!(display_progress(&after), (2, 3, 3));
    }

    /// Pack first, then a card: the pack is behind, the counter is 1.
    #[test]
    fn pack_to_next_card_transition() {
        let slots = vec![pack_slot(11), normal_slot("после")];
        let state = state_from(slots, 2);
        let mut after = state.clone();
        after.current_index = 1;
        assert_eq!(display_progress(&after), (1, 2, 2));
    }

    /// The split bar (core + phrases) keeps its contract in cards:
    /// the pack is one core card, phrases stay 1:1.
    #[test]
    fn pack_inside_core_with_phrase_tail() {
        let slots = vec![normal_slot("core1"), pack_slot(11), normal_slot("фраза")];
        // LessonState::core_count counts SLOTS (2 core slots + 1 phrase).
        let state = state_from(slots, 2);
        let mut mid = state.clone();
        mid.current_index = 1;
        let (current, total, core) = display_progress(&mid);
        assert_eq!(current, 1);
        assert_eq!(total, 3);
        assert_eq!(core, 2);
        // The LessonProgress label contract: core_done/phrase_done split.
        let core_done = current.min(core);
        let phrase_done = current.saturating_sub(core);
        assert_eq!((core_done, phrase_done), (1, 0));
    }

    /// Premiere of an example (#528 v3): zero cards — the denominator
    /// excludes it and the counter does not move while it is showing;
    /// the following pack is one card.
    #[test]
    fn example_premiere_contributes_zero_cards() {
        let slots = vec![normal_slot("слово"), premiere_slot(), pack_slot(3)];
        let state = state_from(slots, 3);
        let mut at_premiere = state.clone();
        at_premiere.current_index = 1;
        assert_eq!(display_progress(&at_premiere), (1, 2, 2));
        let mut at_pack = state.clone();
        at_pack.current_index = 2;
        assert_eq!(display_progress(&at_pack), (1, 2, 2));
    }

    /// A degenerate empty pack (unreachable in production — the view
    /// generator degrades it to Normal) must not zero the counter.
    #[test]
    fn empty_pack_still_counts_one_card() {
        let slots = vec![pack_slot(0), normal_slot("рядом")];
        let state = state_from(slots, 2);
        let mut mid = state.clone();
        mid.current_index = 1;
        assert_eq!(display_progress(&mid), (1, 2, 2));
    }
    /// uwuwu #3447: a kanji triad is one card — progress counts it once,
    /// at the last step.
    #[test]
    fn kanji_triad_counts_once_at_its_last_step() {
        use origa::domain::{
            KanjiMeaningCard, KanjiWordReadingCard, KanjiWritingCard, QuizCard, QuizMode,
            QuizOption,
        };
        let shared = Ulid::new();
        let card: Card = serde_json::from_str(
            r#"{"Vocabulary":{"word":{"text":"test"},"reverse_side":null,"pos":null}}"#,
        )
        .expect("deserialize stand-in card");
        let options = vec![QuizOption::new_simple("a".to_string(), true)];
        let meaning = LessonCard::new(
            shared,
            LessonCardView::KanjiMeaning(KanjiMeaningCard::new(
                card.clone(),
                QuizCard::new(card.clone(), options.clone(), QuizMode::Single),
                Vec::new(),
            )),
            false,
        );
        let reading = LessonCard::new(
            shared,
            LessonCardView::KanjiWordReading(KanjiWordReadingCard::new(
                card.clone(),
                "相手".to_string(),
                String::new(),
                options,
                0,
                None,
            )),
            false,
        );
        let writing = LessonCard::new(
            shared,
            LessonCardView::KanjiWriting(KanjiWritingCard::new(
                card,
                "язык".to_string(),
                String::new(),
                origa::dictionary::kanji_structure::Layout::LeftRight,
                Vec::new(),
                Vec::new(),
            )),
            false,
        );
        let slots = vec![
            (Ulid::new(), meaning),
            (Ulid::new(), reading),
            (Ulid::new(), writing),
            normal_slot("потом"),
        ];
        let state = state_from(slots, 4);

        for index in 0..=2 {
            let mut s = state.clone();
            s.current_index = index;
            let (current, total, _) = display_progress(&s);
            assert_eq!(total, 2, "the triad plus one card");
            assert_eq!(current, 0, "index {index}: the triad has not completed yet");
        }
        let mut done = state.clone();
        done.current_index = 3;
        let (current, total, _) = display_progress(&done);
        assert_eq!((current, total), (1, 2));
    }
}
