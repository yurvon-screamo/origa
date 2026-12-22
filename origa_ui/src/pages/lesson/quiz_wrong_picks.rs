use crate::i18n::*;
use crate::ui_components::{MarkdownText, MarkdownVariant, Text, TextSize, TypographyVariant};
use leptos::prelude::*;
use origa::domain::QuizOption;
use std::collections::HashSet;

use super::quiz_ledger::OptionMark;

/// Localized reading-type tag of a quiz option. The domain tag stays a
/// machine value (`ON`/`KUN`, uwuwu#2265) — localization is the UI
/// layer's job. Unknown tags pass through as-is. Deliberately NOT
/// uppercased: CSS `uppercase` would mangle the RU term «онъёми».
pub(crate) fn reading_tag_label(i18n: I18nContext<crate::i18n::Locale>, tag: &str) -> String {
    match tag {
        "ON" => t_string!(i18n, kanji_page.on_reading).to_string(),
        "KUN" => t_string!(i18n, kanji_page.kun_reading).to_string(),
        other => other.to_string(),
    }
}

/// The first half of every quiz result in a lesson (uwuwu#2994): the
/// wrong picks, struck through as plain lines of text above the answer
/// block. Nothing renders on a correct answer or «не знаю» — the result
/// is then the answer block alone. The owner's rule: the struck wrong
/// answer, then the answer body; no tiles.
#[component]
pub fn QuizWrongPicks(
    options: Vec<QuizOption>,
    /// Result marks per option index; `None` on the question side.
    #[prop(into)]
    marks: Signal<Option<Vec<OptionMark>>>,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
) -> impl IntoView {
    view! { <MarkedPicks options marks wanted=OptionMark::Wrong prefix="quiz-wrong-pick" known_kanji /> }
}

/// The answer body of a quiz whose card has no full-card expand (the
/// word quiz: the expand renders nothing, uwuwu#2994 review): the right
/// option(s) as plain lines of text. A miss or «не знаю» names them
/// with the «Правильный ответ» label; a correct answer shows the line
/// alone (the learner's pick IS the answer).
#[component]
pub fn QuizCorrectPicks(
    options: Vec<QuizOption>,
    /// Result marks per option index; `None` on the question side.
    #[prop(into)]
    marks: Signal<Option<Vec<OptionMark>>>,
    /// Whether the «Правильный ответ» label stands above the lines.
    #[prop(into)]
    labelled: Signal<bool>,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
) -> impl IntoView {
    let i18n = use_i18n();
    view! {
        <div class="flex flex-col gap-1">
            <Show when=move || labelled.get()>
                <Text
                    size=TextSize::Default
                    variant=TypographyVariant::Muted
                    class="text-center"
                    test_id="quiz-correct-answer-label"
                >
                    {t!(i18n, lesson.ledger_row_correct_answer)}
                </Text>
            </Show>
            <MarkedPicks options marks wanted=OptionMark::Correct prefix="quiz-correct-pick" known_kanji />
        </div>
    }
}

/// The options carrying `wanted`, one plain line each (`{prefix}-{i}`),
/// an option text with its localized reading tag.
#[component]
fn MarkedPicks(
    options: Vec<QuizOption>,
    marks: Signal<Option<Vec<OptionMark>>>,
    wanted: OptionMark,
    prefix: &'static str,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
) -> impl IntoView {
    let i18n = use_i18n();
    view! {
        {options
            .into_iter()
            .enumerate()
            .filter_map(|(index, option): (usize, QuizOption)| {
                let text = StoredValue::new(option.text().to_string());
                let tag_label = StoredValue::new(
                    option
                        .tag()
                        .map(|tag| reading_tag_label(i18n, tag))
                        .unwrap_or_default(),
                );
                let shown = move || {
                    marks.with(|marks| marks.as_ref().and_then(|marks| marks.get(index)) == Some(&wanted))
                };
                (!text.get_value().is_empty()).then(move || {
                    view! {
                        <Show when=shown>
                            <p
                                data-testid=format!("{prefix}-{index}")
                                class=format!(
                                    "flex flex-wrap items-baseline justify-center gap-2 {}",
                                    if wanted == OptionMark::Wrong { "quiz-wrong-pick text-[var(--error)]" } else { "" }
                                )
                            >
                                <span class="text-lg">
                                    <MarkdownText
                                        content=Signal::derive(move || text.get_value())
                                        variant=MarkdownVariant::Default
                                        known_kanji=known_kanji.get()
                                        glue_punctuation=true
                                    />
                                </span>
                                <Show when=move || !tag_label.get_value().is_empty()>
                                    <span class="quiz-wrong-pick-tag text-[10px] font-body tracking-[0.1em] text-[var(--fg-muted)]">
                                        {move || tag_label.get_value()}
                                    </span>
                                </Show>
                            </p>
                        </Show>
                    }
                    .into_any()
                })
            })
            .collect::<Vec<_>>()
        }
    }
}
