use crate::i18n::*;
use crate::ui_components::{MarkdownText, MarkdownVariant, Text, TextSize};
use leptos::prelude::*;
use origa::domain::QuizOption;
use std::collections::HashSet;

use super::quiz_ledger::OptionMark;

/// Localized reading-type tag of a multi-quiz tile. The domain tag stays
/// a machine value (`ON`/`KUN`, uwuwu#2265) — localization is the UI
/// layer's job. Unknown tags pass through as-is. Deliberately NOT
/// uppercased: CSS `uppercase` would mangle the RU term «онъёми».
pub(crate) fn reading_tag_label(i18n: I18nContext<crate::i18n::Locale>, tag: &str) -> String {
    match tag {
        "ON" => t_string!(i18n, kanji_page.on_reading).to_string(),
        "KUN" => t_string!(i18n, kanji_page.kun_reading).to_string(),
        other => other.to_string(),
    }
}

/// The toggle grid of a multi-choice quiz. On the question side the
/// tiles are toggle buttons; once the quiz is submitted (`marks =
/// Some`) the same grid stays mounted as result tiles: picked-correct
/// ✓, missed-correct ✓ with a dashed border, extra picks struck with ✕.
#[component]
pub fn QuizOptionsMulti(
    options: Vec<QuizOption>,
    selected_options: HashSet<usize>,
    on_toggle: Callback<usize>,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
    /// Result marks per option index; `None` on the question side.
    /// A signal: the view stays mounted across the answer.
    #[prop(default = Signal::derive(|| None), into)]
    marks: Signal<Option<Vec<OptionMark>>>,
) -> impl IntoView {
    let selected_stored = StoredValue::new(selected_options);

    view! {
        <div class="grid grid-cols-2 gap-1 sm:gap-2">
            {options
                .iter()
                .enumerate()
                .map(|(index, option): (usize, &QuizOption)| {
                    // Bare digit hint (no brackets): the scenario
                    // lesson-reading-quiz matches option TEXT against
                    // the kanji dictionary after stripping digits and
                    // whitespace — brackets would break the match.
                    let option_text = option.text().to_string();
                    let key_hint = format!("{}", index + 1);
                    let tag = option.tag().map(|t| t.to_string());
                    let text_stored = StoredValue::new(option_text.clone());
                    let tag_stored = StoredValue::new(tag.clone());
                    let mark = marks.with(|marks| marks.as_ref().and_then(|marks| marks.get(index).copied()));

                    view! {
                        <Show
                            when=move || mark.is_some()
                            fallback=move || view! {
                                <MultiOptionButton
                                    index=index
                                    option_text=option_text.clone()
                                    key_hint=key_hint.clone()
                                    selected_options=selected_stored
                                    on_toggle=on_toggle
                                    known_kanji=known_kanji
                                />
                            }.into_any()
                        >
                            {move || view! {
                                <MultiOptionResult
                                    index
                                    option_text=text_stored.get_value()
                                    tag=tag_stored.get_value()
                                    mark=mark.unwrap_or(OptionMark::Dimmed)
                                    known_kanji
                                />
                            }.into_any()}
                        </Show>
                    }
                })
                .collect::<Vec<_>>()
            }
        </div>
    }
}

#[component]
fn MultiOptionButton(
    index: usize,
    option_text: String,
    key_hint: String,
    selected_options: StoredValue<HashSet<usize>>,
    on_toggle: Callback<usize>,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
) -> impl IntoView {
    view! {
        <button
            class=move || {
                let base = "p-1.5 sm:p-2 border text-left transition-all cursor-pointer relative flex flex-col justify-center min-h-[2.25rem]";
                let is_selected = selected_options.get_value().contains(&index);
                if is_selected {
                    format!("{} border-[var(--accent-olive)] bg-[var(--bg-warm)]", base)
                } else {
                    format!("{} border-[var(--border-dark)] bg-[var(--bg-paper)] hover:bg-[var(--bg-aged)]", base)
                }
            }
            data-testid=format!("quiz-option-{}", index)
            on:click=move |_| {
                on_toggle.run(index);
            }
        >
            <div class="flex items-center gap-2 w-full">
                <span
                    class=move || {
                        if selected_options.get_value().contains(&index) {
                            "quiz-option-marker shrink-0 w-3 h-3 bg-[var(--accent-olive)]"
                        } else {
                            "quiz-option-marker shrink-0 w-3 h-3 bg-transparent"
                        }
                    }
                ></span>
                <Text size=TextSize::Default>
                    <MarkdownText
                        content=Signal::derive(move || option_text.clone())
                        variant=MarkdownVariant::Default
                        known_kanji=known_kanji.get()
                        glue_punctuation=true
                    />
                </Text>
            </div>
            <span class="kbd-hint absolute top-1 right-2 text-[var(--fg-muted)] text-xs font-mono pointer-events-none">
                {key_hint}
            </span>
        </button>
    }
}

/// A multi-quiz tile in the result state: the option text with its
/// localized reading tag (ОН/КУН), marked by the outcome.
#[component]
fn MultiOptionResult(
    index: usize,
    option_text: String,
    /// Machine reading tag of the option (`ON`/`KUN`), if any.
    tag: Option<String>,
    mark: OptionMark,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
) -> impl IntoView {
    let i18n = use_i18n();
    // Static domain data: the label is computed once per mount.
    let tag_label = tag.map(|t| reading_tag_label(i18n, &t)).unwrap_or_default();
    view! {
        <div
            class=move || format!(
                "p-1.5 sm:p-2 border text-left relative flex flex-col justify-center min-h-[2.25rem] {}",
                mark.class()
            )
            data-testid=format!("quiz-option-result-{}", index)
        >
            <div class="flex items-center gap-2 w-full">
                <span class="quiz-option-marker shrink-0 w-3 h-3 bg-transparent"></span>
                <Text size=TextSize::Default>
                    <MarkdownText
                        content=Signal::derive(move || option_text.clone())
                        variant=MarkdownVariant::Default
                        known_kanji=known_kanji.get()
                        glue_punctuation=true
                    />
                </Text>
            </div>
            <span class="text-[10px] font-body tracking-[0.1em] text-[var(--fg-muted)]">
                {tag_label}
            </span>
        </div>
    }
}
