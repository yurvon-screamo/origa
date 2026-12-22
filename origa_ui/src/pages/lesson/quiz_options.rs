use crate::ui_components::{MarkdownText, MarkdownVariant, Text, TextSize};
use leptos::prelude::*;
use origa::domain::QuizOption;
use std::collections::HashSet;

use super::quiz_ledger::OptionMark;

/// The options grid of a single-choice quiz. On the question side the
/// tiles are buttons; once the answer is submitted (`marks = Some`) the
/// same grid stays mounted as result tiles: the wrong pick is struck
/// with ✕, the right answer carries ✓, the rest are dimmed.
#[component]
pub fn QuizOptions(
    options: Vec<QuizOption>,
    selected_option: Option<usize>,
    on_select_option: Callback<usize>,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
    /// Result marks per option index; `None` on the question side.
    /// A signal: the view stays mounted across the answer.
    #[prop(default = Signal::derive(|| None), into)]
    marks: Signal<Option<Vec<OptionMark>>>,
) -> impl IntoView {
    view! {
        <div class="grid grid-cols-2 gap-2 sm:gap-3">
            {options
                .iter()
                .enumerate()
                .map(|(index, option): (usize, &QuizOption)| {
                    // Bare digit hint (no brackets): the
                    // lesson-reading-quiz scenario matches option
                    // TEXT against the kanji dictionary after
                    // stripping digits and whitespace — brackets
                    // would break the match. Uniform with the
                    // multi-quiz grid.
                    let base_class = "p-2 sm:p-4 border text-left transition-all cursor-pointer relative flex flex-col justify-center min-h-[4rem] quiz-option-neutral";
                    let selected_ring = if selected_option == Some(index) {
                        "ring-2 ring-[var(--accent-olive)]"
                    } else {
                        ""
                    };
                    let class = format!("{} {}", base_class, selected_ring);
                    let key_hint = format!("{}", index + 1);
                    let option_text = option.text().to_string();
                    let mark = marks.with(|marks| marks.as_ref().and_then(|marks| marks.get(index).copied()));

                    let class_stored = StoredValue::new(class);
                    let hint_stored = StoredValue::new(key_hint);
                    let text_stored = StoredValue::new(option_text);
                    view! {
                        <Show
                            when=move || mark.is_some()
                            fallback=move || view! {
                                <button
                                    class=class_stored.get_value()
                                    data-testid=format!("quiz-option-{}", index)
                                    on:click=move |_| {
                                        on_select_option.run(index);
                                    }
                                >
                                    <Text size=TextSize::Default>
                                        <MarkdownText
                                            content=Signal::derive(move || text_stored.get_value().clone())
                                            variant=MarkdownVariant::Default
                                            known_kanji=known_kanji.get()
                                            glue_punctuation=true
                                        />
                                    </Text>
                                    <span class="kbd-hint absolute top-1 right-2 text-[var(--fg-muted)] text-xs font-mono pointer-events-none">
                                        {hint_stored.get_value()}
                                    </span>
                                </button>
                            }.into_any()
                        >
                            {move || view! {
                                <div
                                    class=move || format!(
                                        "p-2 sm:p-4 border text-left relative flex flex-col justify-center min-h-[4rem] {}",
                                        mark.unwrap_or(OptionMark::Dimmed).class()
                                    )
                                    data-testid=format!("quiz-option-result-{}", index)
                                >
                                    <Text size=TextSize::Default>
                                        <MarkdownText
                                            content=Signal::derive(move || text_stored.get_value().clone())
                                            variant=MarkdownVariant::Default
                                            known_kanji=known_kanji.get()
                                            glue_punctuation=true
                                        />
                                    </Text>
                                </div>
                            }.into_any()}
                        </Show>
                    }
                })
                .collect::<Vec<_>>()
            }
        </div>
    }
}
