use crate::i18n::*;
use crate::ui_components::{
    DisplayText, FuriganaText, Heading, HeadingLevel, Text, TextSize, TypographyVariant,
    is_speech_supported, speak_word, stop_current_audio,
};
use leptos::prelude::*;
use origa::domain::{Card as DomainCard, ContrastOption, NativeLanguage, QuizCard};
use std::collections::HashSet;

use super::card_text::{card_question_text, display_question_text};
use super::card_type::CardType;
use super::dont_know_button::DontKnowButton;
use super::lesson_card_header::{
    LessonCardHeaderAudioButton, LessonCardTagsQuiz, forward_header_audio,
};
use super::lesson_card_shell::LessonCardShell;
use super::next_card_button::NextCardButton;
use super::quiz_full_card_expand::QuizFullCardExpand;
use super::quiz_ledger::{OptionMark, count_mark, single_marks};
use super::quiz_options::QuizOptions;
use super::quiz_result::QuizResult;
use super::quiz_wrong_picks::{QuizCorrectPicks, QuizWrongPicks};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum QuizVariant {
    #[default]
    Meaning,
    Reading,
    Grammar,
}

/// Reading-quiz selections speak the chosen option (owner request):
/// interactive audio feedback for the reading the user picked. Other
/// variants stay silent — meaning/grammar options are native text, not
/// pronunciations. Muted lessons never speak.
fn should_speak_reading_selection(
    variant: QuizVariant,
    is_muted: bool,
    speech_supported: bool,
) -> bool {
    variant == QuizVariant::Reading && !is_muted && speech_supported
}

#[component]
pub fn QuizCardView(
    quiz_card: QuizCard,
    show_result: Signal<bool>,
    selected_option: Option<usize>,
    on_select_option: Callback<usize>,
    on_dont_know: Callback<()>,
    dont_know_selected: Signal<bool>,
    native_language: NativeLanguage,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
    #[prop(optional)] quiz_variant: QuizVariant,
    #[prop(default = Signal::derive(|| false))] waiting_for_next: Signal<bool>,
    #[prop(default = Callback::new(|_: ()| {}))] on_next_card: Callback<()>,
    // Base word the grammar form was built from. Lesson container forwards
    // only QuizCard to this view, which shows the rule title as the question
    // and inflected forms as options — without this prop the base word is
    // invisible (#502). Shown only for QuizVariant::Grammar.
    #[prop(default = None)] grammar_base_word: Option<String>,
    // uwuwu #3447 (US-2): kanji meaning quizzes carry their look-alike
    // options with differing components; on a wrong pick the answer side
    // shows the pair and what differs.
    #[prop(default = None)] contrast_target: Option<char>,
    #[prop(default = Vec::new())] contrast_options: Vec<ContrastOption>,
) -> impl IntoView {
    let i18n = use_i18n();
    let card = quiz_card.card().clone();
    let card_type = CardType::from(&card);
    let lang = native_language;
    let part_of_speech = card.vocabulary_part_of_speech();

    let question_text = card_question_text(&card, &lang, card_type);
    let question = StoredValue::new(question_text.clone());
    let display_question = StoredValue::new(display_question_text(&card, &lang, card_type));
    let options: StoredValue<Vec<origa::domain::QuizOption>> =
        StoredValue::new(quiz_card.options().to_vec());
    let base_word_stored = StoredValue::new(grammar_base_word);
    let card_stored = StoredValue::new(card.clone());
    let contrast_stored = StoredValue::new(contrast_options);

    let quiz_result = move || {
        if dont_know_selected.get() && show_result.get() {
            return QuizResult::DontKnow;
        }
        if let Some(selected) = selected_option {
            let opts = options.get_value();
            if let Some(opt) = opts.get(selected) {
                return if opt.is_correct() {
                    QuizResult::Correct
                } else {
                    QuizResult::Incorrect
                };
            }
        }
        QuizResult::None
    };

    let quiz_kanji_glyph: StoredValue<Option<String>> = StoredValue::new(match &card {
        DomainCard::Kanji(_) => Some(card_question_text(&card, &lang, card_type)),
        _ => None,
    });

    let lesson_ctx = use_context::<super::lesson_state::LessonContext>();
    let question_text = question.get_value();

    // Reading selections speak the picked option: single-select clicks and
    // keyboard [1..n] both funnel through the wrapped callback below.
    let speak_selected_reading = {
        let lesson_ctx = lesson_ctx.clone();
        Callback::new(move |index: usize| {
            let is_muted = lesson_ctx
                .as_ref()
                .map(|ctx| ctx.is_muted.get_untracked())
                .unwrap_or(false);
            if !should_speak_reading_selection(quiz_variant, is_muted, is_speech_supported()) {
                return;
            }
            if let Some(option) = options.get_value().get(index) {
                speak_word(option.text(), 1.0);
            }
        })
    };
    let on_select_with_speech = {
        let speak = speak_selected_reading;
        Callback::new(move |index: usize| {
            speak.run(index);
            on_select_option.run(index);
        })
    };

    Effect::new(move |_| {
        let is_muted = lesson_ctx
            .as_ref()
            .map(|ctx| ctx.is_muted.get_untracked())
            .unwrap_or(false);
        if !show_result.get() && card_type != CardType::Kanji && is_speech_supported() && !is_muted
        {
            speak_word(&question_text, 1.0);
        }
    });

    on_cleanup(move || {
        stop_current_audio();
    });

    // Mirrors `QuizFullCardExpand`: only kanji and grammar cards carry a
    // full-card block; a word card's answer is the right option.
    let card_has_expand = matches!(card, DomainCard::Kanji(_) | DomainCard::Grammar(_));

    let quiz_audio_props = Signal::derive(move || {
        Some(forward_header_audio(
            card_type,
            display_question.get_value(),
        ))
    });
    let tags_row: ChildrenFn = std::sync::Arc::new(move || {
        view! {
                <LessonCardTagsQuiz
                    card_type=card_type
                    quiz_variant=quiz_variant
                    part_of_speech=part_of_speech.clone()
                />
        }
        .into_any()
    });
    let header_audio_row: ChildrenFn = std::sync::Arc::new(move || {
        view! { <LessonCardHeaderAudioButton audio=quiz_audio_props /> }.into_any()
    });

    // The answer is read inside the card body (uwuwu#2994): the struck
    // wrong picks, then the answer block; no verdict strip below the
    // card.
    let result_marks = move || single_marks(quiz_result(), &options.get_value(), selected_option);

    // Action footer below the card: the only
    // home of quiz buttons (direction B). Question side shows the
    // submission action; result side shows the next-card button.
    let footer_row: ChildrenFn = {
        std::sync::Arc::new(move || {
            view! {
                <Show when=move || !show_result.get()>
                    <DontKnowButton
                        dont_know_selected
                        disabled=show_result
                        on_click=on_dont_know
                    />
                </Show>
                <Show when=move || waiting_for_next.get() && show_result.get()>
                    <NextCardButton on_next_card=on_next_card />
                </Show>
            }
            .into_any()
        })
    };

    view! {
        <LessonCardShell
            tags=tags_row
            header_audio=header_audio_row
            footer=footer_row
            card_class=Signal::derive(|| super::LESSON_CARD_CLASS_COMPACT.to_string())
            test_id="lesson-card-root"
        >
        <div class="text-center mb-0.5 sm:mb-1 px-12 sm:px-0">
                <Show when=move || quiz_kanji_glyph.get_value().is_none()>
                    <div class="mb-4">
                        <Heading level=HeadingLevel::H2>
                            <FuriganaText text=display_question.get_value() known_kanji=known_kanji.get() native_language=native_language with_kanji_tooltip=true/>
                        </Heading>
                    </div>
                    // Grammar quizzes conjugate a base word that is not part of
                    // the question (title) or the options (inflected forms).
                    // Show it explicitly, mirroring the practice session (#502).
                    <Show when=move || {
                        quiz_variant == QuizVariant::Grammar
                            && base_word_stored.get_value().is_some_and(|s| !s.is_empty())
                    }>
                        <div
                            class="mb-4 font-serif text-2xl text-[var(--fg-black)]"
                            data-testid="lesson-grammar-base-word"
                        >
                            <FuriganaText
                                text=base_word_stored.get_value().unwrap_or_default()
                                known_kanji=known_kanji.get()
                                native_language=native_language
                            />
                        </div>
                    </Show>
                </Show>

                <Show when=move || quiz_kanji_glyph.get_value().is_some()>
                    {move || {
                        quiz_kanji_glyph.get_value().map(|kanji: String| {
                            // The reading-quiz answer side must fit the
                            // result block, the correct answer and the
                            // kanji name (#822) — the writing animation
                            // under the big glyph ate that space (owner
                            // request: just remove it). The question side
                            // keeps the same big glyph, no animation.
                            view! {
                                <div class="mb-3 sm:mb-6">
                                    <DisplayText test_id="lesson-quiz-kanji">
                                        {kanji}
                                    </DisplayText>
                                </div>
                            }
                        })
                    }}
                </Show>

                <Show when=move || !show_result.get()>
                    <Text size=TextSize::Default variant=TypographyVariant::Muted class="mt-4">
                        {match quiz_variant {
                            QuizVariant::Meaning => t!(i18n, lesson.choose_answer).into_any(),
                            QuizVariant::Reading => t!(i18n, lesson.choose_reading).into_any(),
                            QuizVariant::Grammar => t!(i18n, lesson.choose_grammar).into_any(),
                        }}
                    </Text>
                </Show>
            </div>

            // Result body (uwuwu#2994, owner's rule): the struck wrong
            // picks first, then the answer block. `quiz-result-body` and
            // its `data-quiz-*` counts are present on the result side only.
            <div
                data-testid=move || show_result.get().then_some("quiz-result-body")
                data-quiz-struck=move || result_marks().map(|marks| count_mark(&marks, OptionMark::Wrong)).unwrap_or(0)
                class="quiz-result-body flex flex-col"
            >
                <Show when=move || show_result.get()>
                    {move || {
                        let wrong = match (contrast_target, selected_option) {
                            (Some(target), Some(index)) => {
                                let opts = options.get_value();
                                let picked = opts.get(index);
                                match picked {
                                    Some(option) if !option.is_correct() => {
                                        let entries = contrast_stored.get_value();
                                        entries
                                            .iter()
                                            .find(|o| o.text() == option.text())
                                            .cloned()
                                            .map(|entry| (target, entry))
                                    },
                                    _ => None,
                                }
                            },
                            _ => None,
                        };
                        wrong
                            .map(|(target, entry)| {
                                view! {
                                    <div
                                        data-testid="kanji-contrast"
                                        class="flex items-center justify-center gap-4 mb-4"
                                    >
                                        <span class="text-center">
                                            <span
                                                data-testid="kanji-contrast-target"
                                                class="font-serif text-3xl"
                                            >
                                                {target.to_string()}
                                            </span>
                                            <span class="block font-mono text-sm mt-1">
                                                {entry.target_differing().join(" ")}
                                            </span>
                                        </span>
                                        <span class="font-mono text-sm opacity-60">"·"</span>
                                        <span class="text-center">
                                            <span
                                                data-testid="kanji-contrast-chosen"
                                                class="font-serif text-3xl"
                                            >
                                                {entry.kanji().to_string()}
                                            </span>
                                            <span class="block font-mono text-sm mt-1">
                                                {entry.own_differing().join(" ")}
                                            </span>
                                        </span>
                                    </div>
                                }
                            })
                    }}
                    <QuizWrongPicks
                        options=options.get_value()
                        marks=Signal::derive(result_marks)
                        known_kanji=known_kanji
                    />
                    // The answer body of the single word quiz: its card
                    // has no full-card expand (only kanji and grammar
                    // cards do), so the right option is the answer.
                    <Show when=move || !card_has_expand>
                        <QuizCorrectPicks
                            options=options.get_value()
                            marks=Signal::derive(result_marks)
                            labelled=Signal::derive(move || quiz_result() != QuizResult::Correct)
                            known_kanji=known_kanji
                        />
                    </Show>
                </Show>
            </div>

            <Show when=move || !show_result.get()>
                <QuizOptions
                    options=options.get_value()
                    selected_option=selected_option
                    on_select_option=on_select_with_speech
                    known_kanji=known_kanji
                />
            </Show>

            // The full-card expand on the result side: kanji cards get
            // the canonical KanjiCardDetails — its «Значение» row carries
            // the same card.answer text the removed #822 name box used to
            // show (the intent «name on the answer side» survives in the
            // details block); grammar cards get the rule expand. Other
            // card kinds render nothing.
            <Show when=move || show_result.get()>
                <QuizFullCardExpand
                    card=card_stored.get_value()
                    native_language=lang
                    known_kanji
                    test_id="quiz-full-card-expand"
                />
            </Show>

        </LessonCardShell>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rstest::rstest]
    #[case::reading_unmuted_supported(QuizVariant::Reading, false, true, true)]
    #[case::muted_lesson_never_speaks(QuizVariant::Reading, true, true, false)]
    #[case::no_tts_environment(QuizVariant::Reading, false, false, false)]
    #[case::meaning_variant_stays_silent(QuizVariant::Meaning, false, true, false)]
    #[case::grammar_variant_stays_silent(QuizVariant::Grammar, false, true, false)]
    fn reading_selection_speaks_only_for_reading_quizzes_in_unmuted_tts_env(
        #[case] variant: QuizVariant,
        #[case] is_muted: bool,
        #[case] speech_supported: bool,
        #[case] expected: bool,
    ) {
        assert_eq!(
            should_speak_reading_selection(variant, is_muted, speech_supported),
            expected
        );
    }
}
