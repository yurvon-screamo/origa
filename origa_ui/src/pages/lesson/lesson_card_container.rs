use super::audio_recall_card::AudioRecallCardView;
use super::kanji_constructor_card::KanjiConstructorCardView;
use super::kanji_word_reading_card::KanjiWordReadingCardView;
use super::keyboard_handler::{KeyboardActions, create_keyboard_handler, is_typing_target};
use super::lesson_card_renderer::render_lesson_card;
use super::lesson_state::LessonContext;
use super::on_audio_select::create_on_audio_select;
use super::on_constructor_check::create_on_constructor_check;
use super::on_dont_know::create_on_dont_know;
use super::on_quiz_select::create_on_quiz_select;
use super::on_rate::{create_on_rate_callback, create_rating_free_advance_callback};
use super::on_yesno_select::create_on_yesno_select;
use super::phrase_card::PhraseCardView;
use super::quiz_card::QuizCardView;
use super::quiz_card::QuizVariant;
use super::yesno_card_view::YesNoCardView;
use crate::pages::lesson::card_type::CardType;
use crate::ui_components::stop_current_audio;
use leptos::prelude::*;
use leptos::task::spawn_local;

use leptos_use::use_event_listener;
use origa::domain::{LessonCardView, Rating};
use ulid::Ulid;

#[component]
pub fn LessonCardContainer() -> impl IntoView {
    let lesson_ctx = expect_context::<LessonContext>();
    let lesson_state = lesson_ctx.lesson_state;
    let audio_mode_active = lesson_ctx.audio_mode_active;
    let is_rating = RwSignal::new(None::<Ulid>);
    let known_kanji = lesson_ctx.known_kanji;
    let native_language = lesson_ctx.native_language;
    // До move `lesson_ctx` в keyboard handler (RwSignal Copy): сигнал мьюта
    // нужен монтированию пачки связок (#808, озвучка чтения при раскрытии).
    let is_muted = lesson_ctx.is_muted;

    let show_answer = move || {
        lesson_state.update(|state| {
            state.showing_answer = true;
        });
    };

    let on_rate_callback = create_on_rate_callback(lesson_state, lesson_ctx.clone(), is_rating);
    let on_rating_free_advance =
        create_rating_free_advance_callback(lesson_state, lesson_ctx.is_completed);

    let on_quiz_select = create_on_quiz_select(lesson_state);
    let on_constructor_check = create_on_constructor_check(lesson_state);

    let on_yesno_select = create_on_yesno_select(lesson_state);

    let on_quiz_dont_know = create_on_dont_know(lesson_state);
    let on_yesno_dont_know = create_on_dont_know(lesson_state);

    // The audio self-assessment forwards into the shared rating pipeline
    // and advances the lesson immediately (ADR-050) — no manual «Далее»
    // step on the AudioRecall answer side.
    let on_audio_select = create_on_audio_select(lesson_state, on_rate_callback);

    // Replay speaks the CURRENT card's word: manual replay is an explicit
    // user action and is not gated by the lesson mute (a textless card
    // without sound is unanswerable).
    let on_replay_audio = Callback::new(move |_: ()| {
        let state = lesson_state.get_untracked();
        let Some(slot_id) = state.card_ids.get(state.current_index) else {
            return;
        };
        let Some(lesson_card) = state.cards.get(slot_id) else {
            return;
        };
        if !matches!(lesson_card.view(), LessonCardView::AudioRecall(_)) {
            return;
        }
        let word = lesson_card
            .card()
            .question(&native_language.get_untracked())
            .map(|q| q.text().to_string())
            .unwrap_or_default();
        crate::ui_components::speak_word(&word, 1.0);
    });

    let on_next_card = Callback::new(move |_: ()| {
        let state = lesson_state.get();
        // Kanji triad middle steps advance rating-free (uwuwu #3447):
        // the single review rating lands on the last step.
        if super::lesson_state::triad_kind(&state, state.current_index)
            == super::lesson_state::TriadKind::Step
        {
            on_rating_free_advance.run(());
            return;
        }
        // Pure-manual advance contract: every on_* handler that
        // flips `waiting_for_next` MUST also set `pending_rating`. A `None`
        // here means a handler forgot — fail loudly in debug. In release we
        // fall back to `Rating::Again`, the more conservative SRS choice
        // (re-show the card soon) rather than `Good`, which would silently
        // inflate intervals and skew FSRS parameters.
        debug_assert!(
            state.pending_rating.is_some(),
            "on_next_card invoked without pending_rating — handler bug"
        );
        let rating = state.pending_rating.unwrap_or(Rating::Again);
        on_rate_callback.run(rating);
    });

    let counter_repository = lesson_ctx.repository.clone();

    // #528 v3: the example's binary self-assessment rates (or lazily
    // creates) the sentence's OWN SRS card and then advances — the word
    // owner's schedule is never touched. The is_rating gate is taken
    // SYNCHRONOUSLY before the spawn (the keyboard handler's early exit
    // covers keys for free). This one callback serves BOTH input paths
    // (uwuwu#2992): the 1/2 keys via KeyboardActions and the answer-side
    // buttons via render_lesson_card → ExampleRecallCard, which receive
    // the same callback and the same rating_disabled_sig the rating
    // buttons use — so clicks/taps rate exactly like keys do.
    let on_example_answer = {
        let is_completed = lesson_ctx.is_completed;
        let repository = lesson_ctx.repository.clone();
        let advance = on_rating_free_advance;
        Callback::new(move |understood: bool| {
            if is_rating.get_untracked().is_some() {
                return;
            }
            let state = lesson_state.get_untracked();
            let Some(slot_id) = state.card_ids.get(state.current_index).copied() else {
                return;
            };
            let Some(lesson_card) = state.cards.get(&slot_id) else {
                return;
            };
            let LessonCardView::Example {
                card, sentence_id, ..
            } = lesson_card.view()
            else {
                return;
            };
            let word = match card {
                origa::domain::Card::Vocabulary(vocab) => vocab.word().text().to_string(),
                origa::domain::Card::Example(example) => example.word().to_string(),
                _ => return,
            };
            let sentence_id = *sentence_id;
            is_rating.set(Some(slot_id));
            let repository = repository.clone();
            let is_rating_cell = is_rating;
            spawn_local(async move {
                let use_case = origa::use_cases::RateExampleUseCase::new(&repository);
                if let Err(e) = use_case.execute(&word, sentence_id, understood).await {
                    tracing::warn!(error = ?e, word, sentence_id, "Example rating failed — advancing anyway");
                }
                is_rating_cell.set(None);
                // Advance regardless: a failed rating must not turn the
                // card into a dead end (the card's fallback philosophy).
                let _ = is_completed;
                advance.run(());
            });
        })
    };

    let handle_keydown = create_keyboard_handler(
        lesson_ctx,
        is_rating,
        lesson_state,
        KeyboardActions {
            on_rate: on_rate_callback,
            on_quiz_select,
            on_yesno_select,
            on_quiz_dont_know,
            on_yesno_dont_know,
            on_audio_answer: on_audio_select,
            on_replay_audio,
            show_answer: Box::new(show_answer),
            on_next_card,
            on_example_answer,
        },
    );

    let current_lesson_card = Memo::new(move |_| {
        let state = lesson_state.get();
        state
            .card_ids
            .get(state.current_index)
            .and_then(|id| state.cards.get(id))
            .cloned()
    });

    let is_quiz_mode = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::Quiz(_)))
            .unwrap_or(false)
    });

    let is_yesno_mode = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::YesNo(_)))
            .unwrap_or(false)
    });

    let is_phrase_listen_mode = Memo::new(move |_| {
        // Live phrase-listen quiz only: a muted showing (mode sampled
        // false) falls through to the default branch, where the renderer
        // maps it to the Normal phrase card — the same degradation
        // contract as AudioRecall (mute applies to the NEXT card, never
        // mid-answer).
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::PhraseListen { .. }))
            .unwrap_or(false)
            && audio_mode_active.get()
    });

    let is_kanji_meaning_mode = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::KanjiMeaning(_)))
            .unwrap_or(false)
    });

    let is_kanji_word_reading_mode = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::KanjiWordReading(_)))
            .unwrap_or(false)
    });

    let is_kanji_writing_mode = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::KanjiWriting(_)))
            .unwrap_or(false)
    });

    let is_grammar_quiz_mode = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::GrammarQuiz(_)))
            .unwrap_or(false)
    });

    // Live AudioRecall showing: the view says AudioRecall AND the mode was
    // sampled available for this showing (audio source + not muted). A
    // degraded AudioRecall card falls through to the default branch below,
    // where the renderer maps it to the Normal path — one routing scheme,
    // no empty render in any combination.
    let is_audio_recall_active = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::AudioRecall(_)))
            .unwrap_or(false)
            && audio_mode_active.get()
    });

    // Lesson-state projections shared by every card view below, created
    // ONCE here: card components read them from Effects, and per-card
    // `Signal::derive`s inside the Show branches die with the rendered
    // fragment — a late-scheduled effect after an advance would read a
    // disposed signal. Container scope outlives every card fragment.
    let show_answer_sig = Signal::derive(move || lesson_state.get().showing_answer);
    let dont_know_sig = Signal::derive(move || lesson_state.get().dont_know_selected);
    let waiting_for_next_sig = Signal::derive(move || lesson_state.get().waiting_for_next);
    // Fully correct run (uwuwu #3447, tester bug 2): the constructor's
    // answer side carries the rating pair so the learner can veto the
    // pending Good; any wrong step keeps the silent Again + «Next».
    let triad_all_correct_sig = Signal::derive(move || {
        let state = lesson_state.get();
        state.waiting_for_next && state.pending_rating == Some(Rating::Good)
    });
    let rating_disabled_sig = Signal::derive(move || is_rating.get().is_some());
    let known_kanji_sig = Signal::from(known_kanji);

    on_cleanup(move || {
        stop_current_audio();
    });

    let _ = use_event_listener(document(), leptos::ev::keydown, move |ev| {
        if is_typing_target(ev.target().as_ref()) {
            return;
        }
        handle_keydown(ev);
    });

    // Оценка связки пачки: только память ячейки (CounterReview), мимо
    // rate_card — семантика и дневная статистика не затрагиваются.
    // is_last сериализует advance ПОСЛЕ сохранения рейтинга (канон и
    // история бага — док-комментарий prop on_rate_binding сессии).
    // Продвигаем и при ошибке сохранения: замороженная карта не должна
    // запирать урок.
    let on_rate_counter_binding = Callback::new(
        move |(card_id, number, rating, is_last): (ulid::Ulid, u8, Rating, bool)| {
            let repository = counter_repository.clone();
            let advance = on_rating_free_advance;
            spawn_local(async move {
                if let Err(e) = origa::use_cases::RateCounterBindingUseCase::new(&repository)
                    .execute(card_id, number, rating)
                    .await
                {
                    tracing::warn!(error = ?e, "Counter binding rating failed");
                }
                if is_last {
                    advance.run(());
                }
            });
        },
    );

    let is_counter_bindings_mode = Memo::new(move |_| {
        current_lesson_card
            .get()
            .map(|c| matches!(c.view(), LessonCardView::CounterBindings { .. }))
            .unwrap_or(false)
    });

    view! {
        <Show when=move || current_lesson_card.get().is_some()>
            <Show when=move || !is_quiz_mode.get() && !is_yesno_mode.get() && !is_phrase_listen_mode.get() && !is_grammar_quiz_mode.get() && !is_kanji_meaning_mode.get() && !is_kanji_word_reading_mode.get() && !is_kanji_writing_mode.get() && !is_audio_recall_active.get() && !is_counter_bindings_mode.get()>
                {move || {
                    current_lesson_card.get().map(|lesson_card| {
                        render_lesson_card(
                            lesson_card,
                            show_answer_sig,
                            Callback::new(move |_| show_answer()),
                            on_rate_callback,
                            on_rating_free_advance,
                            on_example_answer,
                            rating_disabled_sig,
                            known_kanji_sig,
                            native_language,
                        )
                    })
                }}
            </Show>

            <Show when=move || is_quiz_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::Quiz(quiz) = lesson_card.into_view() {
                            let state = lesson_state.get();
                            let selected_option = state.selected_quiz_option;

                            Some(view! {
                                <QuizCardView
                                    quiz_card=quiz
                                    show_result=show_answer_sig
                                    selected_option=selected_option
                                    on_select_option=on_quiz_select
                                    on_dont_know=on_quiz_dont_know
                                    dont_know_selected=dont_know_sig
                                    native_language=native_language.get()
                                    known_kanji=known_kanji_sig
                                    waiting_for_next=waiting_for_next_sig
                                    on_next_card=on_next_card
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>


            <Show when=move || is_counter_bindings_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        let card_id = lesson_card.card_id();
                        if let LessonCardView::CounterBindings { card, items } =
                            lesson_card.into_view()
                        {
                            let on_rate_binding = Callback::new(
                                move |(number, rating, is_last): (u8, Rating, bool)| {
                                    on_rate_counter_binding.run((card_id, number, rating, is_last));
                                },
                            );
                            Some(view! {
                                <super::counter_bindings_session::CounterBindingsSession
                                    card=card
                                    items=items
                                    on_rate_binding=on_rate_binding
                                    is_muted=is_muted
                                    test_id=Signal::derive(|| "counter-bindings-card".to_string())
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>

            <Show when=move || is_yesno_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::YesNo(yesno) = lesson_card.into_view() {
                            let state = lesson_state.get();
                            let selected_answer = state.selected_yesno_answer;

                            Some(view! {
                                <YesNoCardView
                                    yesno_card=yesno
                                    show_result=show_answer_sig
                                    selected_answer=selected_answer
                                    on_answer=on_yesno_select
                                    on_dont_know=on_yesno_dont_know
                                    dont_know_selected=dont_know_sig
                                    native_language=native_language.get()
                                    known_kanji=known_kanji_sig
                                    waiting_for_next=waiting_for_next_sig
                                    on_next_card=on_next_card
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>

            <Show when=move || is_phrase_listen_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::PhraseListen { card, audio_file, options } = lesson_card.into_view() {
                            let state = lesson_state.get();
                            let selected_option = state.selected_quiz_option;
                            let card_type = CardType::from(&card);
                            let phrase_text = card.question(&native_language.get()).ok().map(|q| q.text().to_string());

                            Some(view! {
                                <PhraseCardView
                                    card_type=card_type
                                    audio_file=audio_file
                                    options=options
                                    show_result=show_answer_sig
                                    selected_option=selected_option
                                    on_select_option=on_quiz_select
                                    on_dont_know=on_quiz_dont_know
                                    dont_know_selected=state.dont_know_selected
                                    phrase_text=phrase_text
                                    known_kanji=known_kanji_sig
                                    waiting_for_next=waiting_for_next_sig
                                    on_next_card=on_next_card
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>

            <Show when=move || is_audio_recall_active.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::AudioRecall(card) = lesson_card.into_view() {
                            Some(view! {
                                <AudioRecallCardView
                                    card=card
                                    show_result=show_answer_sig
                                    on_answer=on_audio_select
                                    on_reveal=Callback::new(move |_| show_answer())
                                    on_replay=on_replay_audio
                                    native_language=native_language.get()
                                    known_kanji=known_kanji_sig
                                    disabled=rating_disabled_sig
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>

            <Show when=move || is_kanji_meaning_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::KanjiMeaning(km) = lesson_card.into_view() {
                            let state = lesson_state.get();
                            let selected_option = state.selected_quiz_option;
                            let target = match km.card() {
                                origa::domain::Card::Kanji(kc) => {
                                    kc.kanji().text().chars().next()
                                },
                                _ => None,
                            };
                            let contrast_options = km.contrast().to_vec();

                            Some(view! {
                                <QuizCardView
                                    quiz_card=km.quiz().clone()
                                    show_result=show_answer_sig
                                    selected_option=selected_option
                                    on_select_option=on_quiz_select
                                    on_dont_know=on_quiz_dont_know
                                    dont_know_selected=dont_know_sig
                                    native_language=native_language.get()
                                    known_kanji=known_kanji_sig
                                    contrast_target=target
                                    contrast_options=contrast_options
                                    waiting_for_next=waiting_for_next_sig
                                    on_next_card=on_next_card
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>

            <Show when=move || is_kanji_word_reading_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::KanjiWordReading(kr) = lesson_card.into_view() {
                            let state = lesson_state.get();
                            let selected_option = state.selected_quiz_option;

                            Some(view! {
                                <KanjiWordReadingCardView
                                    reading=kr
                                    show_result=show_answer_sig
                                    selected_option=selected_option
                                    on_select_option=on_quiz_select
                                    on_dont_know=on_quiz_dont_know
                                    dont_know_selected=dont_know_sig
                                    native_language=native_language.get()
                                    known_kanji=known_kanji_sig
                                    waiting_for_next=waiting_for_next_sig
                                    on_next_card=on_next_card
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>

            <Show when=move || is_kanji_writing_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::KanjiWriting(kw) = lesson_card.into_view() {
                            Some(view! {
                                <KanjiConstructorCardView
                                    writing=kw
                                    show_result=show_answer_sig
                                    on_submit_placement=on_constructor_check
                                    waiting_for_next=waiting_for_next_sig
                                    on_next_card=on_next_card
                                    on_rate=on_rate_callback
                                    show_rating_buttons=triad_all_correct_sig
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>

            <Show when=move || is_grammar_quiz_mode.get()>
                {move || {
                    current_lesson_card.get().and_then(|lesson_card| {
                        if let LessonCardView::GrammarQuiz(gq) = lesson_card.into_view() {
                            let state = lesson_state.get();
                            let selected_option = state.selected_quiz_option;
                            // QuizCardView receives only the inner QuizCard (rule title
                            // as question, inflected forms as options). Forward the
                            // base word explicitly so it stays visible (#502).
                            let base_word = gq.word_text().to_string();

                            Some(view! {
                                <QuizCardView
                                    quiz_card=gq.quiz().clone()
                                    show_result=show_answer_sig
                                    selected_option=selected_option
                                    on_select_option=on_quiz_select
                                    on_dont_know=on_quiz_dont_know
                                    dont_know_selected=dont_know_sig
                                    native_language=native_language.get()
                                    known_kanji=known_kanji_sig
                                    quiz_variant=QuizVariant::Grammar
                                    grammar_base_word=Some(base_word)
                                    waiting_for_next=waiting_for_next_sig
                                    on_next_card=on_next_card
                                />
                            })
                        } else {
                            None
                        }
                    })
                }}
            </Show>
        </Show>
    }
}
