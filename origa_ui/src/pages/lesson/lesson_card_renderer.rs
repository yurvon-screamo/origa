use super::binary_rating_buttons::{BinaryRatingButtons, RatingButtons};
use super::example_recall_card::ExampleRecallCard;
use super::lesson_card::LessonCard as LessonCardComponent;
use crate::i18n::*;
use leptos::prelude::*;
use origa::domain::{Card, GrammarInfo, LessonCard, LessonCardView, NativeLanguage, Rating};
use std::collections::HashSet;

struct LessonCardParams {
    card: Card,
    is_reversed: bool,
    grammar_info: Option<GrammarInfo>,
    /// Grammar badge in the tags row — false for mutated word cards: the
    /// mutation rule already leads the answer body, a tag duplicate is
    /// noise (owner request).
    show_grammar_badge: bool,
}

// Same allowance as KanjiSlide (acquaintance_view): the renderer's
// signature mirrors the container's callback set.
#[allow(clippy::too_many_arguments)]
pub(in crate::pages::lesson) fn render_lesson_card(
    lesson_card: LessonCard,
    show_answer: Signal<bool>,
    on_show_answer: Callback<()>,
    on_rate_callback: Callback<Rating>,
    on_example_advance: Callback<()>,
    on_example_answer: Callback<bool>,
    disabled: Signal<bool>,
    known_kanji: Signal<HashSet<char>>,
    native_language: RwSignal<NativeLanguage>,
) -> impl IntoView {
    // #528: the example-recall companion owns its whole interaction flow
    // (sentence question → reveal translation → binary self-assessment).
    // The self-assessment rates the example's OWN card via
    // on_example_answer (uwuwu#2992 — the same callback the 1/2 keys
    // fire); the word card's FSRS schedule stays untouched. start/end stay
    // payload of the wire variant (no highlight in this view — the
    // owner-requested token translator does not carry ranges).
    if let LessonCardView::Example {
        sentence_id, audio, ..
    } = lesson_card.clone().into_view()
    {
        return view! {
            <ExampleRecallCard
                sentence_id=sentence_id
                audio=audio
                known_kanji=known_kanji
                show_answer=show_answer
                on_show_answer=on_show_answer
                on_advance=on_example_advance
                on_example_answer=on_example_answer
                disabled=disabled
            />
        }
        .into_any();
    }

    let params = match lesson_card.into_view() {
        LessonCardView::Normal(card) => {
            let grammar_info = match &card {
                Card::Grammar(grc) => {
                    let lang = native_language.get();
                    let title = grc
                        .pattern(&lang)
                        .ok()
                        .map(|q| q.text().to_string())
                        .unwrap_or_default();
                    Some(GrammarInfo::new(Some(*grc.rule_id()), title, String::new()))
                },
                _ => None,
            };
            LessonCardParams {
                card,
                is_reversed: false,
                grammar_info,
                show_grammar_badge: true,
            }
        },
        LessonCardView::Reversed(card) => LessonCardParams {
            card,
            is_reversed: true,
            grammar_info: None,
            show_grammar_badge: true,
        },
        // AudioRecall degrades to the Normal rendering path when audio is
        // unavailable (the container decides via `audio_mode_active`); the
        // renderer itself is degradation-agnostic and maps the variant
        // unconditionally.
        LessonCardView::AudioRecall(card) => LessonCardParams {
            card,
            is_reversed: false,
            grammar_info: None,
            show_grammar_badge: true,
        },
        // Example recall (#528) degrades to Normal the same way: the word
        // card renders as usual and the compact example shows on the answer
        // side (WordExampleLine). The dedicated full-screen reading-recall
        // view lands with the lesson-view PR.
        LessonCardView::Example { card, .. } => LessonCardParams {
            card,
            is_reversed: false,
            grammar_info: None,
            show_grammar_badge: true,
        },
        // Muted PhraseListen degrades the same way (the container gates it
        // via `audio_mode_active`): the base phrase card renders as Normal
        // — translations + rating buttons. The quiz fields (audio_file,
        // options) are dropped; the Normal path builds its own phrase
        // audio path from the phrase id.
        LessonCardView::PhraseListen { card, .. } => LessonCardParams {
            card,
            is_reversed: false,
            grammar_info: None,
            show_grammar_badge: true,
        },
        LessonCardView::GrammarMutated { card, grammar_info } => LessonCardParams {
            card,
            is_reversed: false,
            grammar_info: Some(grammar_info),
            show_grammar_badge: false,
        },
        // Слот пачки связок рендерится контейнером отдельным режимом —
        // сюда не доходит (exhaustiveness).
        LessonCardView::CounterBindings { .. }
        | LessonCardView::Quiz(_)
        | LessonCardView::KanjiMeaning(_)
        | LessonCardView::KanjiWordReading(_)
        | LessonCardView::KanjiWriting(_)
        | LessonCardView::YesNo(_)
        | LessonCardView::GrammarQuiz(_) => {
            return ().into_any();
        },
    };

    let is_phrase = matches!(params.card, Card::Phrase(_));

    if is_phrase {
        let phrase_audio_path = match &params.card {
            Card::Phrase(pc) => Some(format!("phrases/audio/{}.opus", pc.phrase_id())),
            _ => None,
        };

        // The phrase card speaks the practice vocabulary («понял / не
        // понял»), normal cards the FSRS pair («Знаю» / «Не знаю») — same
        // binary row, different labels and test ids.
        let i18n = use_i18n();
        view! {
            <LessonCardComponent
                card=params.card
                is_reversed=params.is_reversed
                show_answer
                on_show_answer=on_show_answer
                grammar_info=params.grammar_info
                native_language=native_language.get()
                known_kanji=known_kanji
                audio_path=phrase_audio_path
                show_grammar_badge=params.show_grammar_badge
            />

            <Show when=move || show_answer.get()>
                <BinaryRatingButtons
                    left_label=Signal::derive(move || t_string!(i18n, lesson.did_not_understand).to_string())
                    right_label=Signal::derive(move || t_string!(i18n, lesson.understood).to_string())
                    left_test_id="lesson-phrase-rating-did-not-understand"
                    right_test_id="lesson-phrase-rating-understood"
                    left_hint="[1]"
                    right_hint="[2]"
                    disabled=disabled
                    // Explicit user rating (uwuwu#3102): see binary_rating_buttons.
                    on_left=Callback::new(move |_| on_rate_callback.run(Rating::Again))
                    on_right=Callback::new(move |_| on_rate_callback.run(Rating::Good))
                />
            </Show>
        }
        .into_any()
    } else {
        view! {
            <LessonCardComponent
                card=params.card
                is_reversed=params.is_reversed
                show_answer
                on_show_answer=on_show_answer
                grammar_info=params.grammar_info
                native_language=native_language.get()
                known_kanji=known_kanji
                audio_path=None
                show_grammar_badge=params.show_grammar_badge
            />

            <Show when=move || show_answer.get()>
                <RatingButtons on_rate=on_rate_callback disabled=disabled />
            </Show>
        }
        .into_any()
    }
}
