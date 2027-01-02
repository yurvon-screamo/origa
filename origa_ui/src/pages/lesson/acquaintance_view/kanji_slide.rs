//! Kanji presentation slide: glyph, components and details.

use super::super::kanji_card_details::{ComponentDisplay, KanjiCardDetails};
use crate::ui_components::{KanjiAnimation, KanjiTileGlyph, ReadingItem};
use leptos::prelude::*;
use origa::dictionary::kanji_components::StrokeTile;
use origa::domain::NativeLanguage;
use std::collections::HashSet;

#[component]
pub(super) fn KanjiSlide(
    kanji: String,
    name: String,
    zones: Vec<StrokeTile>,
    components: Option<Vec<ComponentDisplay>>,
    example_words: Option<Vec<(String, String)>>,
    on_readings: Option<Vec<ReadingItem>>,
    kun_readings: Option<Vec<ReadingItem>>,
    known_kanji: RwSignal<HashSet<char>>,
    native_language: NativeLanguage,
) -> impl IntoView {
    view! {
        <div class="text-center" data-testid="acquaintance-kanji-slide">
            // Статичный знак рядом с анимацией черт: на
            // сложных кандзи анимация не даёт зафиксировать форму —
            // статичная версия остаётся для фокуса, анимация показывает
            // порядок черт. Колонки не стекаются: глиф + анимация (109px)
            // + зазор влезают в мобильную ширину карточки.
            <div class="flex items-center justify-center gap-6 sm:gap-10">
                <p
                    class="font-serif text-6xl sm:text-8xl text-[var(--fg-black)] leading-none"
                    data-testid="acquaintance-kanji-static"
                >
                    {kanji.clone()}
                </p>
                <KanjiAnimation
                    kanji=kanji.clone()
                    fallback=None
                    test_id=Signal::derive(|| "acquaintance-kanji-animation".to_string())
                />
            </div>
            // uwuwu #3481: the tiles the constructor step will ask for,
            // each in its place and size — shown here so it never asks cold.
            <Show when={let zone_count = zones.len(); move || zone_count >= 2}>
                <div
                    data-testid="acquaintance-kanji-zones"
                    class="flex items-stretch justify-center gap-2 mt-4"
                >
                    {zones
                        .iter()
                        .map(|tile| {
                            view! {
                                <div
                                    data-testid="acquaintance-kanji-zone"
                                    class="border-2 border-dashed border-[var(--fg-muted)] p-2 flex items-center justify-center"
                                >
                                    <KanjiTileGlyph
                                        strokes=tile.strokes.clone()
                                        frame=tile.frame
                                        class="w-9 h-9 text-[var(--fg-black)]"
                                    />
                                </div>
                            }
                        })
                        .collect::<Vec<_>>()}
                </div>
            </Show>
            <KanjiCardDetails
                kanji
                name
                components
                example_words
                on_readings
                kun_readings
                known_kanji=known_kanji.get_untracked()
                native_language=native_language
            />
        </div>
    }
}
