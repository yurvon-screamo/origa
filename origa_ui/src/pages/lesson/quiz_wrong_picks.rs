use crate::i18n::*;
use crate::ui_components::{MarkdownText, MarkdownVariant};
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
    let i18n = use_i18n();
    view! {
        {options
            .into_iter()
            .enumerate()
            .filter_map(|(index, option): (usize, QuizOption)| {
                let text = StoredValue::new(option.text().to_string());
                let tag_label = option
                    .tag()
                    .map(|tag| reading_tag_label(i18n, tag))
                    .unwrap_or_default();
                let wrong = move || {
                    marks.with(|marks| marks.as_ref().and_then(|marks| marks.get(index)) == Some(&OptionMark::Wrong))
                };
                (!text.get_value().is_empty()).then(move || {
                    view! {
                        <Show when=wrong>
                            <p
                                data-testid=format!("quiz-wrong-pick-{index}")
                                class="quiz-wrong-pick flex flex-wrap items-baseline justify-center gap-2 text-[var(--error)]"
                            >
                                <span class="text-lg">
                                    <MarkdownText
                                        content=Signal::derive(move || text.get_value())
                                        variant=MarkdownVariant::Default
                                        known_kanji=known_kanji.get()
                                        glue_punctuation=true
                                    />
                                </span>
                                <span class="quiz-wrong-pick-tag text-[10px] font-body tracking-[0.1em] text-[var(--fg-muted)]">
                                    {tag_label.clone()}
                                </span>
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
