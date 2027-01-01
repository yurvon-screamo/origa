use crate::i18n::*;
use crate::ui_components::{
    FuriganaText, KanjiTileGlyph, KanjiViewMode, KanjiWritingSection, MarkdownText,
    MarkdownVariant, ReadingGroup, ReadingItem, Text, TextSize, TypographyVariant,
};
use leptos::prelude::*;
use origa::domain::NativeLanguage;
use std::collections::HashSet;

use super::details_toggle::LessonDetailsToggle;

#[derive(Clone, Debug, PartialEq)]
pub struct ComponentDisplay {
    /// Stroke paths of the component tile (KanjiVG); empty when the
    /// components dictionary carries no tile, then `symbol` is shown.
    pub strokes: Vec<String>,
    /// Frame `[x, y, w, h]` of the tile on the 109×109 canvas.
    pub frame: [f32; 4],
    pub symbol: Option<char>,
    pub name: String,
    pub description: String,
}

/// The glyph of a component chip: its strokes when the data has them,
/// else the element character.
#[component]
fn ComponentGlyph(component: ComponentDisplay) -> impl IntoView {
    if component.strokes.is_empty() {
        return view! {
            <Text size=TextSize::Large class="text-primary">
                {component.symbol.map(String::from).unwrap_or_else(|| "?".to_string())}
            </Text>
        }
        .into_any();
    }
    view! {
        <KanjiTileGlyph
            strokes=component.strokes
            frame=component.frame
            class="w-9 h-9 shrink-0 text-primary"
            test_id="kanji-component-glyph"
        />
    }
    .into_any()
}

#[component]
pub fn KanjiCardDetails(
    kanji: String,
    name: String,
    components: Option<Vec<ComponentDisplay>>,
    example_words: Option<Vec<(String, String)>>,
    on_readings: Option<Vec<ReadingItem>>,
    kun_readings: Option<Vec<ReadingItem>>,
    #[prop(into)] known_kanji: Signal<HashSet<char>>,
    native_language: NativeLanguage,
) -> impl IntoView {
    let i18n = use_i18n();
    let kanji_stored = StoredValue::new(kanji);
    let name_stored = StoredValue::new(name);
    let components_stored = StoredValue::new(components);
    let examples_stored = StoredValue::new(example_words);
    let on_readings_stored = StoredValue::new(on_readings);
    let kun_readings_stored = StoredValue::new(kun_readings);

    let details_expanded = RwSignal::new(false);

    view! {
        <div class="my-6 space-y-4 max-w-max mx-auto">
            // Lesson cards inherit the muted-tag rare styling from ReadingGroup,
            // but the "rare" hint label is intentionally omitted: the lesson is
            // an active-recall context where a textual rare-marker would pull
            // attention toward the very readings we are de-emphasising. The
            // muted style alone is enough; the explanatory label lives on the
            // kanji-detail page where the student is browsing, not recalling.
            <ReadingGroup
                label=Signal::derive(move || i18n.get_keys().lesson().on_yomi().inner().to_string())
                readings=on_readings_stored
            />
            <ReadingGroup
                label=Signal::derive(move || i18n.get_keys().lesson().kun_yomi().inner().to_string())
                readings=kun_readings_stored
            />

            <div class="flex gap-4 items-start text-left">
                <div class="lesson-detail-label">
                    <Text size=TextSize::Default variant=TypographyVariant::Muted>
                        {t!(i18n, lesson.meaning)}
                    </Text>
                </div>
                <div class="flex px-2 py-1">
                    <Text size=TextSize::Large class="text-primary">
                        {name_stored.get_value()}
                    </Text>
                </div>
            </div>
        </div>

        <div class="mt-3">
            <LessonDetailsToggle expanded=details_expanded test_id="kanji-details-toggle" />
        </div>

        <Show when=move || details_expanded.get()>
            <div class="my-6 space-y-4 max-w-max mx-auto">
                <Show when=move || components_stored.get_value().is_some()>
                    // uwuwu#2251: on mobile the label column ate ~35% of
                    // the card width — stack the label over the chips
                    // below sm, keep the row from sm up.
                    <div class="flex flex-col sm:flex-row gap-4 items-start text-left">
                        <div class="lesson-detail-label">
                            <Text size=TextSize::Default variant=TypographyVariant::Muted>
                                {t!(i18n, lesson.radicals)}
                            </Text>
                        </div>
                        <div class="flex flex-wrap gap-2">
                            {move || {
                                components_stored
                                    .get_value()
                                    .unwrap_or_default()
                                    .into_iter()
                                    .map(|component| {
                                        let glyph = view! { <ComponentGlyph component=component.clone() /> };
                                        // Empty name/description mean "no
                                        // translation for this language yet"
                                        // (see `ComponentInfo::name`) — the row
                                        // degrades to the bare symbol instead
                                        // of rendering blank lines. Option
                                        // renders as nothing when None.
                                        let name_view = (!component.name.is_empty()).then(|| {
                                            view! {
                                                <Text size=TextSize::Small class="text-muted-foreground">
                                                    {component.name.clone()}
                                                </Text>
                                            }
                                        });
                                        let description_view =
                                            (!component.description.is_empty()).then(|| {
                                                view! {
                                                    <Text size=TextSize::Small class="text-muted-foreground text-xs">
                                                        {component.description.clone()}
                                                    </Text>
                                                }
                                            });
                                        view! {
                                            <div
                                                data-testid="kanji-component-chip"
                                                class="flex items-start gap-2 px-2 py-1 bg-secondary/30 rounded min-h-9"
                                            >
                                                {glyph}
                                                <div class="flex flex-col justify-center">
                                                    {name_view}
                                                    {description_view}
                                                </div>
                                            </div>
                                        }
                                    })
                                                                            .collect::<Vec<_>>()
                            }}
                        </div>
                    </div>
                </Show>

                <div class="flex gap-4 items-start text-left">
                    <div class="lesson-detail-label">
                        <Text size=TextSize::Default variant=TypographyVariant::Muted>
                            {t!(i18n, lesson.writing)}
                        </Text>
                    </div>
                    <KanjiWritingSection
                        kanji=kanji_stored.get_value()
                        mode=KanjiViewMode::Frames
                    />
                </div>
            </div>

            <Show when=move || examples_stored.get_value().is_some()>
                <div class="my-6">
                    <Text size=TextSize::Default variant=TypographyVariant::Muted class="mb-3 block text-left">
                        {t!(i18n, lesson.examples)}
                    </Text>
                    <div class="grid grid-cols-2 sm:grid-cols-3 gap-3 text-left">
                        {move || {
                            examples_stored.get_value().map(|examples| {
                                examples
                                    .into_iter()
                                    .map(|(word, meaning)| {
                                        let meaning_stored = StoredValue::new(meaning);
                                        view! {
                                            <div class="p-2 bg-[var(--bg-aged)] rounded">
                                                <Text size=TextSize::Default class="font-bold">
                                                    <FuriganaText text=word known_kanji=known_kanji.get() native_language=native_language with_kanji_tooltip=true/>
                                                </Text>
                                                <MarkdownText
                                                    content=Signal::derive(move || meaning_stored.get_value())
                                                    variant=MarkdownVariant::Compact
                                                    class="text-[var(--fg-muted)]"
                                                    known_kanji=known_kanji.get()
                                                />
                                            </div>
                                        }
                                    })
                                    .collect::<Vec<_>>()
                            })
                        }}
                    </div>
                </div>
            </Show>
        </Show>
    }
}
