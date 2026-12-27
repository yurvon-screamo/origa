use super::lesson_state::LessonContext;
use super::lesson_state::LessonState;
use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use origa::domain::{LessonCardView, QuizMode, Rating};
use ulid::Ulid;

pub struct KeyboardActions {
    pub on_rate: Callback<Rating>,
    pub on_quiz_select: Callback<usize>,
    pub on_yesno_select: Callback<bool>,
    pub on_quiz_dont_know: Callback<()>,
    pub on_yesno_dont_know: Callback<()>,
    pub on_quiz_toggle: Callback<usize>,
    pub on_quiz_submit: Callback<()>,
    pub on_audio_answer: Callback<bool>,
    pub on_replay_audio: Callback<()>,
    pub show_answer: Box<dyn Fn()>,
    pub on_next_card: Callback<()>,
    /// #528: binary self-assessment on the example companion's ANSWER
    /// side. Rating-free — must never reach on_rate.
    pub on_example_answer: Callback<bool>,
}

/// Keys that dismiss the feedback card under the pure-manual advance
/// contract (quiz/yesno/phrase feedback cards; see ADR-050 for the
/// AudioRecall exception): Space, Enter, or any single digit (0-9). Used
/// in `waiting_for_next` state to advance to the next card without an
/// auto-advance timer. Multi-character strings are rejected so that stray
/// synthetic events do not advance the card.
fn is_dismiss_key(key: &str) -> bool {
    matches!(key, " " | "Enter")
        || key.len() == 1 && key.chars().next().is_some_and(|c| c.is_ascii_digit())
}
pub fn create_keyboard_handler(
    lesson_ctx: LessonContext,
    is_rating: RwSignal<Option<Ulid>>,
    lesson_state: RwSignal<LessonState>,
    actions: KeyboardActions,
) -> impl Fn(KeyboardEvent) {
    move |ev: KeyboardEvent| {
        let key = ev.key();
        let state = lesson_state.get();

        if lesson_ctx.is_completed.get() || is_rating.get().is_some() {
            return;
        }

        // Pure-manual advance contract (quiz/yesno/phrase feedback cards):
        // when the user is held on the feedback card (waiting_for_next),
        // Space, Enter, or any digit dismisses it and advances to the next
        // card. The previous 1500ms auto-advance timer is gone — this is
        // the only path forward from the feedback card.
        if state.waiting_for_next && is_dismiss_key(&key) {
            ev.prevent_default();
            actions.on_next_card.run(());
            return;
        }

        let current_card_id = state.card_ids.get(state.current_index);
        let current_card = current_card_id.and_then(|id| state.cards.get(id));

        // Слот пачки связок счётного суффикса несёт СВОЮ клавиатуру
        // (Space — reveal, 1/2 — классический рейтинг связки, issue #415).
        // Общий хендлер здесь обязан молчать: иначе 1/2 рейтят СЕМАНТИКУ
        // карты (StandardLesson) и прыгают с карты в середине пачки —
        // двойная обработка одного нажатия.
        if current_card.is_some_and(|c| matches!(c.view(), LessonCardView::CounterBindings { .. }))
        {
            return;
        }

        let is_multi_quiz = current_card
            .map(|c| {
                matches!(c.view(), LessonCardView::KanjiReadingQuiz(q) if q.mode() == QuizMode::Multi)
            })
            .unwrap_or(false);

        let is_quiz = current_card
            .map(|c| {
                matches!(
                    c.view(),
                    LessonCardView::Quiz(_)
                        | LessonCardView::KanjiReadingQuiz(_)
                        | LessonCardView::GrammarQuiz(_)
                )
            })
            .unwrap_or(false);
        // Example companion (#528): Space reveals the translation through
        // the shared pipeline; on the answer side 1/2 push the binary
        // self-assessment through on_example_answer (rating-free).
        let is_example = current_card
            .map(|c| matches!(c.view(), LessonCardView::Example { .. }))
            .unwrap_or(false);
        let is_yesno = current_card
            .map(|c| matches!(c.view(), LessonCardView::YesNo(_)))
            .unwrap_or(false);
        // Live phrase-listen card only: a muted one (mode sampled false)
        // degrades to the Normal phrase card and keeps the Normal keyboard
        // semantics below — the same freeze contract as AudioRecall.
        let is_phrase_listen = current_card
            .map(|c| matches!(c.view(), LessonCardView::PhraseListen { .. }))
            .unwrap_or(false)
            && lesson_ctx.audio_mode_active.get();
        // Live AudioRecall card only: a degraded one (mode sampled false)
        // keeps the Normal keyboard semantics below.
        let is_audio_recall_active = current_card
            .map(|c| matches!(c.view(), LessonCardView::AudioRecall(_)))
            .unwrap_or(false)
            && lesson_ctx.audio_mode_active.get();
        if !state.showing_answer {
            if is_quiz || is_phrase_listen {
                if is_multi_quiz {
                    handle_multi_quiz_key(
                        &ev,
                        &key,
                        &actions.on_quiz_toggle,
                        &actions.on_quiz_submit,
                        &actions.on_quiz_dont_know,
                        !state.selected_quiz_options.is_empty(),
                    );
                } else {
                    handle_quiz_key(
                        &ev,
                        &key,
                        &actions.on_quiz_select,
                        &actions.on_quiz_dont_know,
                    );
                }
                return;
            }

            if is_yesno {
                handle_yesno_key(
                    &ev,
                    &key,
                    &actions.on_yesno_select,
                    &actions.on_yesno_dont_know,
                );
                return;
            }

            if is_audio_recall_active {
                let reveal = &actions.show_answer;
                handle_audio_recall_key(&ev, &key, reveal.as_ref(), &actions.on_replay_audio);
                return;
            }
        }

        // Revealed AudioRecall, answer not yet given: 1 = «Не знаю»,
        // 2 = «Знаю» (the self-assessment lives on the ANSWER side). The
        // rating goes through the shared on_rate pipeline and advances the
        // lesson immediately (ADR-050) — there is no post-answer waiting
        // window on this card type.
        // ORDERING CONTRACT: this branch MUST stay ABOVE the generic
        // rating branch below. Today both map 1→Again/2→Good, so the
        // visible difference is none — the contract guards the FUTURE:
        // the rating scale is free to grow keys (Hard/Easy, four-button
        // semantics) while the audio self-assessment stays binary.
        if is_audio_recall_active && state.showing_answer {
            handle_audio_rate_key(&key, &actions.on_audio_answer);
            return;
        }

        // ORDERING CONTRACT (#528): this branch MUST stay ABOVE the
        // generic rating branch below — otherwise 1/2 on the example
        // companion's answer side would leak a real FSRS rating through
        // on_rate. 1 = didn't understand, 2 = understood; both advance
        // rating-free; other keys stay inert.
        if is_example && state.showing_answer {
            match key.as_str() {
                "1" => {
                    ev.prevent_default();
                    actions.on_example_answer.run(false);
                },
                "2" => {
                    ev.prevent_default();
                    actions.on_example_answer.run(true);
                },
                _ => {},
            }
            return;
        }

        if state.showing_answer && !is_quiz && !is_yesno && !is_phrase_listen {
            handle_rating_key(&key, &actions.on_rate);
            return;
        }

        if key == " "
            && !state.showing_answer
            && !is_quiz
            && !is_yesno
            && !is_phrase_listen
            && !is_audio_recall_active
        {
            ev.prevent_default();
            (actions.show_answer)();
        }
    }
}

fn handle_quiz_key(
    ev: &KeyboardEvent,
    key: &str,
    on_select: &Callback<usize>,
    on_dont_know: &Callback<()>,
) {
    if let Some(index) = key.parse::<usize>().ok().filter(|&i| (1..=4).contains(&i)) {
        ev.prevent_default();
        on_select.run(index - 1);
        return;
    }

    if key == " " {
        ev.prevent_default();
        on_dont_know.run(());
    }
}

fn handle_multi_quiz_key(
    ev: &KeyboardEvent,
    key: &str,
    on_toggle: &Callback<usize>,
    on_submit: &Callback<()>,
    on_dont_know: &Callback<()>,
    has_selections: bool,
) {
    if let Some(index) = key.parse::<usize>().ok().filter(|&i| (1..=8).contains(&i)) {
        ev.prevent_default();
        on_toggle.run(index - 1);
        return;
    }

    match key {
        "Enter" => {
            ev.prevent_default();
            on_submit.run(());
        },
        " " => {
            ev.prevent_default();
            if has_selections {
                on_submit.run(());
            } else {
                on_dont_know.run(());
            }
        },
        _ => {},
    }
}

fn handle_yesno_key(
    ev: &KeyboardEvent,
    key: &str,
    on_select: &Callback<bool>,
    on_dont_know: &Callback<()>,
) {
    match key {
        "1" => {
            ev.prevent_default();
            on_select.run(false);
        },
        "2" => {
            ev.prevent_default();
            on_select.run(true);
        },
        " " => {
            ev.prevent_default();
            on_dont_know.run(());
        },
        _ => {},
    }
}

/// AudioRecall hotkeys before the reveal, resolved from the key name:
/// Space = show the answer (the universal reveal pattern shared with every
/// other card type), Enter = replay the audio.
/// Replay is NOT muted: it is an explicit user action, and a textless
/// card without sound would be unanswerable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioRecallPreRevealKey {
    Replay,
    Reveal,
}

pub(crate) fn resolve_audio_recall_key(key: &str) -> Option<AudioRecallPreRevealKey> {
    match key {
        " " => Some(AudioRecallPreRevealKey::Reveal),
        "Enter" => Some(AudioRecallPreRevealKey::Replay),
        _ => None,
    }
}

fn handle_audio_recall_key(
    ev: &KeyboardEvent,
    key: &str,
    reveal: &dyn Fn(),
    on_replay: &Callback<()>,
) {
    match resolve_audio_recall_key(key) {
        Some(AudioRecallPreRevealKey::Replay) => {
            ev.prevent_default();
            on_replay.run(());
        },
        Some(AudioRecallPreRevealKey::Reveal) => {
            ev.prevent_default();
            reveal();
        },
        None => {},
    }
}

/// AudioRecall rating keys on the ANSWER side: 1 = «Не знаю» (Again),
/// 2 = «Знаю» (Good). Any other key is ignored.
fn handle_audio_rate_key(key: &str, on_answer: &Callback<bool>) {
    match key {
        "1" => on_answer.run(false),
        "2" => on_answer.run(true),
        _ => {},
    }
}

fn handle_rating_key(key: &str, on_rate: &Callback<Rating>) {
    match key {
        "1" => {
            // Explicit user rating (uwuwu#3102): a key is a rating button.
            on_rate.run(Rating::Again);
        },
        "2" => {
            on_rate.run(Rating::Good);
        },
        _ => {},
    }
}

fn is_typing_target_kind(tag_name: &str, is_content_editable: bool) -> bool {
    tag_name.eq_ignore_ascii_case("INPUT")
        || tag_name.eq_ignore_ascii_case("TEXTAREA")
        || is_content_editable
}

pub(crate) fn is_typing_target(target: Option<&web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_ref::<web_sys::HtmlElement>()) else {
        return false;
    };
    is_typing_target_kind(&el.tag_name(), el.is_content_editable())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_and_textarea_are_typing_targets_case_insensitive() {
        assert!(is_typing_target_kind("INPUT", false));
        assert!(is_typing_target_kind("input", false));
        assert!(is_typing_target_kind("TEXTAREA", false));
        assert!(is_typing_target_kind("textarea", false));
    }

    #[test]
    fn contenteditable_is_typing_target_regardless_of_tag() {
        assert!(is_typing_target_kind("DIV", true));
        assert!(is_typing_target_kind("P", true));
        assert!(is_typing_target_kind("SPAN", true));
    }

    #[test]
    fn non_editable_buttons_and_divs_are_not_typing_targets() {
        assert!(!is_typing_target_kind("BUTTON", false));
        assert!(!is_typing_target_kind("DIV", false));
        assert!(!is_typing_target_kind("SPAN", false));
    }

    #[test]
    fn select_is_not_guarded() {
        assert!(!is_typing_target_kind("SELECT", false));
    }

    // Pure-manual advance contract (quiz/yesno/phrase feedback cards): the
    // feedback card is dismissed by Space, Enter, or any digit (0-9). Other
    // keys (e.g. Tab, arrows) do NOT dismiss, so the user can tab away
    // without accidentally advancing.

    #[test]
    fn is_dismiss_key_accepts_space_and_enter() {
        assert!(is_dismiss_key(" "));
        assert!(is_dismiss_key("Enter"));
    }

    #[test]
    fn is_dismiss_key_accepts_any_digit() {
        for d in 0..=9 {
            assert!(is_dismiss_key(&d.to_string()), "digit {d} should dismiss");
        }
    }

    #[test]
    fn is_dismiss_key_rejects_non_dismiss_keys() {
        assert!(!is_dismiss_key("Tab"));
        assert!(!is_dismiss_key("ArrowUp"));
        assert!(!is_dismiss_key("Escape"));
        assert!(!is_dismiss_key("Backspace"));
        assert!(!is_dismiss_key("a"));
        assert!(!is_dismiss_key("k"));
        assert!(!is_dismiss_key("Shift"));
    }

    #[test]
    fn is_dismiss_key_rejects_multi_digit_strings() {
        // Only single digits — "12" or "1a" do not match.
        assert!(!is_dismiss_key("12"));
        assert!(!is_dismiss_key("1a"));
    }

    // ─── AudioRecall keyboard matrix (reveal pattern) ────────────────────
    // The matrix is the essence of the fix: before the reveal only
    // replay/reveal work; the self-assessment digits live on the ANSWER
    // side. The dispatch ORDER inside create_keyboard_handler (audio-rate
    // branch above the generic rating branch) is a separate contract,
    // documented at the branch.

    #[test]
    fn audio_recall_before_reveal_resolves_space_reveal_and_enter_replay() {
        assert_eq!(
            resolve_audio_recall_key(" "),
            Some(AudioRecallPreRevealKey::Reveal)
        );
        assert_eq!(
            resolve_audio_recall_key("Enter"),
            Some(AudioRecallPreRevealKey::Replay)
        );
    }

    #[test]
    fn audio_recall_before_reveal_ignores_digits_and_other_keys() {
        for key in ["1", "2", "a", "Tab", "Backspace", ""] {
            assert_eq!(
                resolve_audio_recall_key(key),
                None,
                "{key:?} must do nothing before the reveal"
            );
        }
    }

    #[test]
    fn audio_rate_keys_map_digits_to_self_assessment() {
        Owner::new().with(|| {
            let answers = RwSignal::new(Vec::<bool>::new());
            let on_answer = Callback::new(move |knows_word: bool| {
                answers.update(|v| v.push(knows_word));
            });

            handle_audio_rate_key("1", &on_answer);
            handle_audio_rate_key("2", &on_answer);
            for ignored in ["Enter", " ", "a", ""] {
                handle_audio_rate_key(ignored, &on_answer);
            }

            assert_eq!(
                answers.get_untracked(),
                vec![false, true],
                "1 = «Не знаю» (false), 2 = «Знаю» (true); other keys ignored"
            );
        });
    }
}
