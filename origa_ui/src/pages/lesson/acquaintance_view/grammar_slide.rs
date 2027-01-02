//! Grammar presentation slide: pattern, explanation and nuances.

use crate::pages::grammar::nuances_section::NuancesSection;
use crate::ui_components::{MarkdownText, MarkdownVariant, example_fences_to_paragraphs};
use leptos::prelude::*;
use origa::dictionary::grammar::{CommonMistake, NuanceNote};
use std::collections::HashSet;

#[component]
#[allow(clippy::too_many_arguments)]
pub(super) fn GrammarSlide(
    pattern: String,
    short_description: String,
    how_to_form: String,
    examples: String,
    explanation: String,
    common_mistakes: Vec<CommonMistake>,
    notes: Vec<NuanceNote>,
    known_kanji: RwSignal<HashSet<char>>,
) -> impl IntoView {
    let stored_pattern = StoredValue::new(pattern);
    let stored_short = StoredValue::new(short_description);
    let stored_how_to = StoredValue::new(how_to_form);
    let stored_examples = StoredValue::new(examples);
    let stored_explanation = StoredValue::new(explanation);
    let stored_mistakes = StoredValue::new(common_mistakes);
    let stored_notes = StoredValue::new(notes);
    let kk = known_kanji.get_untracked();
    let kk_for_how_to = kk.clone();
    let kk_for_examples = kk.clone();
    let kk_for_explanation = kk.clone();
    let kk_for_nuances = kk.clone();
    view! {
        <div class="space-y-4" data-testid="acquaintance-grammar-slide">
            // Паттерн — визуальный якорь слайда (тот же вес, что слово на
            // WordSlide): крупный serif. Локализованное описание — вторичная
            // mono-строка (K-итерация: раньше заголовок-описание был
            // text-3xl, а японский знак под ним — неразборным text-sm).
            <p class="font-serif text-4xl text-[var(--fg-black)] leading-snug word-presentation">
                {stored_pattern.get_value()}
            </p>
            <p class="font-body text-lg text-[var(--fg-muted)]">
                {stored_short.get_value()}
            </p>
            // Определение (explanation) идёт сразу за коротким описанием:
            // таблицы образования и примеры до объяснения не давали
            // понять, что за конструкция (юзер-репорт). Порядок блоков —
            // фиксирован тестом.
            <Show when=move || !stored_explanation.get_value().is_empty()>
                <div data-testid="acquaintance-grammar-explanation">
                    <MarkdownText
                        content=Signal::derive(move || stored_explanation.get_value())
                        known_kanji=kk_for_explanation.clone()
                        variant=Signal::derive(|| MarkdownVariant::Default)
                    />
                </div>
            </Show>
            <Show when=move || !stored_how_to.get_value().is_empty()>
                <div
                    class="border border-[var(--border-light)] bg-[var(--bg-warm)] p-4"
                    data-testid="acquaintance-grammar-how-to-form"
                >
                    <MarkdownText
                        content=Signal::derive(move || stored_how_to.get_value())
                        known_kanji=kk_for_how_to.clone()
                        variant=Signal::derive(|| MarkdownVariant::Compact)
                        class=Signal::derive(|| "markdown-table-scroll".to_string())
                    />
                </div>
            </Show>
            <Show when=move || !stored_examples.get_value().is_empty()>
                <div data-testid="acquaintance-grammar-examples">
                    <MarkdownText
                        content=Signal::derive(move || {
                            example_fences_to_paragraphs(&stored_examples.get_value())
                        })
                        known_kanji=kk_for_examples.clone()
                        variant=Signal::derive(|| MarkdownVariant::Default)
                    />
                </div>
            </Show>
            <Show
                when=move || {
                    !stored_mistakes.get_value().is_empty() || !stored_notes.get_value().is_empty()
                }
            >
                <NuancesSection
                    common_mistakes=stored_mistakes.get_value()
                    notes=stored_notes.get_value()
                    known_kanji=kk_for_nuances.clone()
                    test_id=Signal::derive(|| "acquaintance-grammar-nuances".to_string())
                />
            </Show>
        </div>
    }
}
