use leptos::prelude::*;
use leptos_use::use_event_listener;
use origa::dictionary::kanji_structure::Layout;
use origa::domain::{KanjiWritingCard, Rating};

use crate::i18n::*;
use crate::ui_components::{Heading, HeadingLevel, Text, TextSize, TypographyVariant};

use super::binary_rating_buttons::RatingButtons;
use super::lesson_card_shell::LessonCardShell;
use super::next_card_button::NextCardButton;

fn root_class(layout: Layout) -> &'static str {
    match layout {
        Layout::LeftRight | Layout::SurroundFromLeft => "flex flex-row",
        // ⿻ means the parts lie one over another; the zones are drawn as
        // a stack so the learner reads «overlaid», not «side by side».
        Layout::Overlaid => "grid grid-cols-1 grid-rows-1",
        Layout::TopBottom
        | Layout::Surround
        | Layout::SurroundFromAbove
        | Layout::SurroundFromBelow
        | Layout::SurroundFromUpperLeft
        | Layout::SurroundFromUpperRight
        | Layout::SurroundFromLowerLeft => "flex flex-col",
        Layout::LeftToRight => "grid grid-cols-3",
        Layout::TopToBottom => "grid grid-rows-3",
    }
}

fn zone_children_class(layout: Layout) -> &'static str {
    match layout {
        Layout::TopBottom | Layout::TopToBottom => "flex flex-col items-center justify-center",
        _ => "flex flex-row flex-wrap items-center justify-center",
    }
}

/// Kanji constructor (uwuwu #3447, US-4): place component tiles into the
/// zones of the kanji's structure. Click a zone to select it, then click
/// tiles; digits 1–5 select a zone, the QWERTY row places tiles in bank
/// order, Space checks. After the check, wrong zones are framed red and
/// show the correct components (the error line names what the learner
/// placed); placement is locked. On a fully correct run the footer
/// carries the rating pair instead of «Next» (the single triad rating
/// is the learner's to confirm or veto).
#[component]
pub fn KanjiConstructorCardView(
    writing: KanjiWritingCard,
    show_result: Signal<bool>,
    on_submit_placement: Callback<Vec<Vec<char>>>,
    #[prop(default = Signal::derive(|| false))] waiting_for_next: Signal<bool>,
    #[prop(default = Callback::new(|_: ()| {}))] on_next_card: Callback<()>,
    #[prop(default = Callback::new(|_: Rating| {}))] on_rate: Callback<Rating>,
    /// True when every step of the run is correct (the container's
    /// pending rating is Good): the learner rates Again/Good himself
    /// instead of the silent Good on «Next».
    #[prop(default = Signal::derive(|| false))]
    show_rating_buttons: Signal<bool>,
) -> impl IntoView {
    let i18n = use_i18n();
    let tiles_stored = StoredValue::new(writing.tiles().to_vec());
    let zones_stored = StoredValue::new(writing.zones().to_vec());
    let writing_stored = StoredValue::new(writing.clone());
    let meaning = writing.meaning().to_string();
    let readings = writing.readings().to_string();
    let root_layout = writing.root_layout();
    let zone_count = writing.zones().len();
    let placed: RwSignal<Vec<Vec<char>>> = RwSignal::new(vec![Vec::new(); zone_count]);
    let selected_zone: RwSignal<usize> = RwSignal::new(0);

    let bank_remaining = move |tile: char| -> usize {
        let in_bank = tiles_stored
            .get_value()
            .iter()
            .filter(|t| **t == tile)
            .count();
        let used = placed
            .get_untracked()
            .iter()
            .flat_map(|zone| zone.iter())
            .filter(|t| **t == tile)
            .count();
        in_bank.saturating_sub(used)
    };

    let place_tile = Callback::new(move |tile: char| {
        if show_result.get_untracked() || bank_remaining(tile) == 0 {
            return;
        }
        let zone = selected_zone.get_untracked();
        placed.update(|zones_placed| {
            if let Some(zone_tiles) = zones_placed.get_mut(zone) {
                zone_tiles.push(tile);
            }
        });
    });

    let unplace = Callback::new(move |(zone_index, tile_index): (usize, usize)| {
        if show_result.get_untracked() {
            return;
        }
        placed.update(|zones_placed| {
            if let Some(zone_tiles) = zones_placed.get_mut(zone_index)
                && tile_index < zone_tiles.len()
            {
                zone_tiles.remove(tile_index);
            }
        });
    });

    let check = Callback::new(move |_| {
        if show_result.get_untracked() {
            return;
        }
        on_submit_placement.run(placed.get_untracked());
    });

    // Keyboard: digits select the zone, the QWERTY row places tiles in
    // bank order, Space checks. The container handler stays out of this
    // view before the answer (see keyboard_handler).
    let _keydown = use_event_listener(document(), leptos::ev::keydown, move |ev| {
        if show_result.get_untracked() {
            return;
        }
        let key = ev.key();
        if key == " " {
            ev.prevent_default();
            check.run(());
            return;
        }
        if let Some(digit) = key.parse::<usize>().ok().filter(|d| *d >= 1) {
            let zone = digit - 1;
            if zone < zone_count {
                ev.prevent_default();
                selected_zone.set(zone);
            }
            return;
        }
        let order = ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'];
        let pressed = key.to_lowercase().chars().next().unwrap_or(' ');
        if let Some(index) = order.iter().position(|c| *c == pressed) {
            let mut pool: Vec<char> = Vec::new();
            for tile in tiles_stored.get_value() {
                if bank_remaining(tile) > 0 && !pool.contains(&tile) {
                    pool.push(tile);
                }
            }
            if let Some(tile) = pool.get(index) {
                ev.prevent_default();
                place_tile.run(*tile);
            }
        }
    });

    let any_wrong =
        move || show_result.get() && !writing_stored.get_value().is_correct(&placed.get());

    let error_line = move || {
        let wrong_summary: Vec<String> = placed
            .get()
            .iter()
            .map(|zone| {
                if zone.is_empty() {
                    "?".to_string()
                } else {
                    zone.iter().collect()
                }
            })
            .collect();
        format!("✗ {}", wrong_summary.join(" + "))
    };

    let footer_row: ChildrenFn = {
        std::sync::Arc::new(move || {
            view! {
                <Show when=move || !show_result.get()>
                    <button
                        data-testid="kanji-constructor-check"
                        class="w-full mt-4 p-2 sm:p-4 border text-center transition-all cursor-pointer flex items-center justify-center font-body font-medium border-[var(--fg-black)] bg-[var(--fg-black)] text-[var(--bg-paper)] hover:opacity-80"
                        on:click=move |_| check.run(())
                    >
                        <span>{t!(i18n, lesson.show_answer)}</span>
                        <span class="kbd-hint text-xs font-mono">{"[Space]"}</span>
                    </button>
                </Show>
                <Show when=move || show_result.get() && show_rating_buttons.get()>
                    <RatingButtons on_rate=on_rate />
                </Show>
                <Show when=move || waiting_for_next.get() && show_result.get() && !show_rating_buttons.get()>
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
            <div class="text-center mb-1 px-12 sm:px-0">
                <Heading level=HeadingLevel::H2>
                    {meaning}
                </Heading>
                <Text size=TextSize::Default variant=TypographyVariant::Muted class="mt-1 font-mono">
                    {readings}
                </Text>
            </div>

            <div
                data-testid="kanji-constructor-canvas"
                class=format!(
                    "mx-auto mt-2 w-full max-w-xs aspect-square border-2 border-[var(--fg-black)] {}",
                    root_class(root_layout)
                )
            >
                {zones_stored
                    .get_value()
                    .iter()
                    .enumerate()
                    .map(|(index, zone)| {
                        let zone_id = zone.id();
                        let zone_layout = zone.layout();
                        let writing_ref = writing_stored;
                        view! {
                            <div
                                data-testid=format!("kanji-constructor-zone-{}", zone_id)
                                class=move || {
                                    let base = match writing_ref.get_value().root_layout() {
                                        Layout::Overlaid => "col-start-1 row-start-1 border-2 transition-colors ",
                                        _ => "flex-1 min-h-0 border-2 transition-colors ",
                                    };
                                    let border = if show_result.get() {
                                        if writing_ref.get_value().zone_correct(&placed.get())[index] {
                                            "border-[var(--success)] "
                                        } else {
                                            "border-[var(--error)] "
                                        }
                                    } else if selected_zone.get() == index {
                                        "border-[var(--accent-olive)] border-solid "
                                    } else {
                                        "border-dashed border-[var(--fg-muted)] "
                                    };
                                    format!("{base}{border}")
                                }
                                on:click=move |_| {
                                    if !show_result.get_untracked() {
                                        selected_zone.set(index);
                                    }
                                }
                            >
                                <div class=format!("h-full p-1 {}", zone_children_class(zone_layout))>
                                    {move || {
                                        let placed_now = placed.get();
                                        let zone_correct = writing_stored
                                            .get_value()
                                            .zone_correct(&placed_now)[index];
                                        // After a failed check the zone shows
                                        // the correct components (decision 6);
                                        // the error line below names what the
                                        // learner actually placed.
                                        let shown: Vec<char> =
                                            if show_result.get() && !zone_correct {
                                                writing_stored.get_value().zones()[index]
                                                    .answer()
                                                    .chars()
                                                    .collect()
                                            } else {
                                                placed_now
                                                    .get(index)
                                                    .cloned()
                                                    .unwrap_or_default()
                                            };
                                        shown
                                            .into_iter()
                                            .enumerate()
                                            .map(|(tile_index, tile)| {
                                                view! {
                                                    <button
                                                        data-testid="kanji-constructor-placed"
                                                        class="font-serif text-3xl sm:text-4xl leading-none p-1 cursor-pointer disabled:cursor-default"
                                                        disabled=move || show_result.get()
                                                        on:click=move |_| {
                                                            unplace.run((index, tile_index))
                                                        }
                                                    >
                                                        {tile.to_string()}
                                                    </button>
                                                }
                                            })
                                            .collect::<Vec<_>>()
                                    }}
                                </div>
                            </div>
                        }
                    })
                    .collect::<Vec<_>>()}
            </div>

            <Show when=any_wrong>
                <div data-testid="kanji-constructor-error" class="text-center mt-2 font-mono text-sm text-[var(--error)]">
                    {error_line}
                </div>
            </Show>

            <div
                data-testid="kanji-constructor-bank"
                class="grid grid-cols-4 gap-2 mt-4 max-w-xs mx-auto"
            >
                {tiles_stored
                    .get_value()
                    .iter()
                    .enumerate()
                    .map(|(tile_index, tile)| {
                        let tile = *tile;
                        view! {
                            <button
                                data-testid=format!("kanji-constructor-tile-{}", tile_index)
                                class="font-serif text-2xl sm:text-3xl border-2 border-[var(--fg-black)] py-1 transition-opacity disabled:opacity-30"
                                disabled=move || show_result.get() || bank_remaining(tile) == 0
                                on:click=move |_| place_tile.run(tile)
                            >
                                {tile.to_string()}
                            </button>
                        }
                    })
                    .collect::<Vec<_>>()}
            </div>
        </LessonCardShell>
    }
}
