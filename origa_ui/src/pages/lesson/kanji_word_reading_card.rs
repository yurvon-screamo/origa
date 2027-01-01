use std::collections::HashSet;

use leptos::prelude::*;
use origa::domain::{KanjiWordReadingCard, NativeLanguage, furiganize_segments_kanji_reading};

use crate::i18n::*;
use crate::ui_components::furigana_hover::render_plain_segment;
use crate::ui_components::{Heading, HeadingLevel, Text, TextSize, TypographyVariant};

use super::dont_know_button::DontKnowButton;
use super::lesson_card_shell::LessonCardShell;
use super::next_card_button::NextCardButton;
use super::quiz_options::QuizOptions;

/// Kanji word-reading step (uwuwu #3447, US-3): the word is shown with
/// furigana everywhere except over the studied kanji, and the learner
/// picks its whole reading. The answer side drops the word's furigana
/// rule and shows the translation; a wrong pick gets one error line.
#[component]
pub fn KanjiWordReadingCardView(
    reading: KanjiWordReadingCard,
    show_result: Signal<bool>,
    selected_option: Option<usize>,
    on_select_option: Callback<usize>,
    on_dont_know: Callback<()>,
    dont_know_selected: Signal<bool>,
    native_language: NativeLanguage,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
    #[prop(default = Signal::derive(|| false))] waiting_for_next: Signal<bool>,
    #[prop(default = Callback::new(|_: ()| {}))] on_next_card: Callback<()>,
) -> impl IntoView {
    let i18n = use_i18n();
    let word = reading.word().to_string();
    let target = word.chars().nth(reading.target());
    let options = reading.options().to_vec();
    let picked_text = StoredValue::new(
        selected_option
            .and_then(|index| options.get(index))
            .filter(|option| !option.is_correct())
            .map(|option| option.text().to_string()),
    );
    let word_stored = StoredValue::new(word.clone());
    let translation = StoredValue::new(reading.translation().to_string());

    let question_word = {
        let word = word.clone();
        let known = known_kanji.get_untracked();
        move || {
            let Some(target) = target else {
                return view! { <span class="font-serif">{word.clone()}</span> }.into_any();
            };
            let segments =
                furiganize_segments_kanji_reading(&word, &known, target).unwrap_or_default();
            view! {
                <span class="font-serif">
                    {segments
                        .into_iter()
                        .map(|segment| {
                            render_plain_segment(
                                segment.text().to_string(),
                                segment.reading().map(|r| r.to_string()),
                                segment.is_known(),
                            )
                            .into_any()
                        })
                        .collect::<Vec<_>>()}
                </span>
            }
            .into_any()
        }
    };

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
            footer=footer_row
            card_class=Signal::derive(|| super::LESSON_CARD_CLASS_COMPACT.to_string())
            test_id="lesson-card-root"
        >
            <div class="text-center mb-0.5 sm:mb-1 px-12 sm:px-0">
                <div class="mb-4">
                    <Heading level=HeadingLevel::H2>
                        <Show
                            when=move || show_result.get()
                            fallback=move || question_word()
                        >
                            <crate::ui_components::FuriganaText
                                text=word_stored.get_value()
                                known_kanji=known_kanji.get()
                                native_language=native_language
                            />
                        </Show>
                    </Heading>
                </div>
                <Show when=move || !show_result.get()>
                    <Text size=TextSize::Default variant=TypographyVariant::Muted class="mt-4">
                        {t!(i18n, lesson.choose_reading)}
                    </Text>
                </Show>
                <Show when=move || show_result.get() && picked_text.get_value().is_some()>
                    <div data-testid="kanji-reading-error" class="mt-2 font-mono text-sm">
                        {move || {
                            format!(
                                "✗ {}: {}",
                                word_stored.get_value(),
                                picked_text.get_value().unwrap_or_default()
                            )
                        }}
                    </div>
                </Show>
                <Show when=move || show_result.get() && !translation.get_value().is_empty()>
                    <Text size=TextSize::Default variant=TypographyVariant::Muted class="mt-4">
                        {move || translation.get_value()}
                    </Text>
                </Show>
            </div>
            <Show when=move || !show_result.get()>
                <QuizOptions
                    options=options.clone()
                    selected_option=selected_option
                    on_select_option=on_select_option
                    known_kanji=known_kanji
                />
            </Show>
        </LessonCardShell>
    }
}
