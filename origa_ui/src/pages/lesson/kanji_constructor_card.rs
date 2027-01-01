use leptos::prelude::*;
use leptos_use::use_event_listener;
use origa::dictionary::kanji_components::{COMPONENT_CANVAS, StrokeTile};
use origa::domain::{ConstructorZone, KanjiWritingCard, Rating};

use crate::i18n::*;
use crate::ui_components::{
    Heading, HeadingLevel, KanjiStrokePaths, KanjiTileGlyph, Text, TextSize, TypographyVariant,
};

use super::binary_rating_buttons::RatingButtons;
use super::lesson_card_shell::LessonCardShell;
use super::next_card_button::NextCardButton;

const ZONE_BASE: &str = "absolute border-2 transition-colors cursor-pointer ";
const TILE_KEY_ROW: [char; 10] = ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'];

/// Machine-readable state of a zone: empty before the check, then
/// `correct` or `wrong`.
fn zone_state(correct: bool, result_shown: bool) -> &'static str {
    match (result_shown, correct) {
        (false, _) => "",
        (true, true) => "correct",
        (true, false) => "wrong",
    }
}

/// Border of a zone: green or red after the check, the accent for the
/// selected zone, a dashed muted frame otherwise.
fn zone_border(selected: bool, state: Option<bool>) -> &'static str {
    match state {
        Some(true) => "border-solid border-[var(--success)] ",
        Some(false) => "border-solid border-[var(--error)] ",
        None if selected => "border-solid border-[var(--accent-olive)] ",
        None => "border-dashed border-[var(--fg-muted)] ",
    }
}

/// Strokes of the canvas: the tiles the learner placed; after the check
/// every zone shows its right tile (uwuwu #3447, decision 6) together with
/// the strokes no tile holds, so the answer is the whole glyph — the error
/// line below keeps what the learner placed.
fn canvas_tiles(writing: &KanjiWritingCard, placed: &[Option<usize>], result: bool) -> Vec<String> {
    if result {
        return writing
            .zones()
            .iter()
            .flat_map(|zone| zone.strokes().iter().cloned())
            .chain(writing.rest_strokes().iter().cloned())
            .collect();
    }
    placed
        .iter()
        .flatten()
        .filter_map(|index| writing.tiles().get(*index))
        .flat_map(|tile| tile.strokes.iter().cloned())
        .collect()
}

/// `style` placing a zone over its frame on the canvas, in percent of
/// the canvas, with the later zone on top (a frame may sit inside another).
fn zone_style(zone: &ConstructorZone, index: usize) -> String {
    let [x, y, w, h] = zone.frame();
    let scale = 100.0 / COMPONENT_CANVAS;
    format!(
        "left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;z-index:{}",
        x * scale,
        y * scale,
        w * scale,
        h * scale,
        index
    )
}

/// Tiles of the bank that are still unplaced, in bank order; a tile that
/// repeats another one is one option while a copy remains.
fn free_tiles(bank: &[StrokeTile], placed: &[Option<usize>]) -> Vec<usize> {
    let mut used = vec![false; bank.len()];
    for index in placed.iter().flatten() {
        if let Some(slot) = used.get_mut(*index) {
            *slot = true;
        }
    }
    let mut seen: Vec<&[String]> = Vec::new();
    (0..bank.len())
        .filter(|index| !used[*index])
        .filter(|index| {
            let strokes = bank[*index].strokes.as_slice();
            let fresh = !seen.contains(&strokes);
            seen.push(strokes);
            fresh
        })
        .collect()
}

/// Kanji constructor (uwuwu #3481, US-1): place stroke tiles into the
/// zones of the kanji's shape — each zone is a part of the glyph at its
/// place and size, the placed tile draws its strokes there. Click a zone
/// to select it, then click a tile; digits 1–5 select a zone, the QWERTY
/// row places the free tiles in bank order, Space checks. After the
/// check, zones are framed green or red and the error line names what the
/// learner placed (the strokes of a wrong tile stay on the canvas next to
/// the right ones, both readable by place); placement is locked. On a
/// fully correct run the footer carries the rating pair instead of
/// «Next» (the single triad rating is the learner's to confirm or veto).
#[component]
pub fn KanjiConstructorCardView(
    writing: KanjiWritingCard,
    show_result: Signal<bool>,
    on_submit_placement: Callback<Vec<Option<usize>>>,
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
    let zone_count = writing.zones().len();
    // One tile per zone, named by its bank index; `None` until placed.
    let placed: RwSignal<Vec<Option<usize>>> = RwSignal::new(vec![None; zone_count]);
    let selected_zone: RwSignal<usize> = RwSignal::new(0);

    // Inside a reactive closure (the `disabled` attribute) the placement
    // is read tracked, so a placed tile leaves the bank on screen.
    let free_tiles_now = move || free_tiles(&tiles_stored.get_value(), &placed.get());

    let place_tile = Callback::new(move |bank_index: usize| {
        if show_result.get_untracked() || bank_index >= tiles_stored.get_value().len() {
            return;
        }
        let zone = selected_zone.get_untracked();
        let free = free_tiles(&tiles_stored.get_value(), &placed.get_untracked());
        if !free.contains(&bank_index) {
            return;
        }
        placed.update(|zones| {
            if let Some(slot) = zones.get_mut(zone) {
                *slot = Some(bank_index);
            }
        });
    });

    let unplace = Callback::new(move |zone_index: usize| {
        if show_result.get_untracked() {
            return;
        }
        placed.update(|zones| {
            if let Some(slot) = zones.get_mut(zone_index) {
                *slot = None;
            }
        });
    });

    let check = Callback::new(move |_| {
        if show_result.get_untracked() {
            return;
        }
        on_submit_placement.run(placed.get_untracked());
    });

    // Keyboard: digits select the zone, the QWERTY row places the free
    // tiles in bank order, Space checks. The container handler stays out of
    // this view before the answer (see keyboard_handler).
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
        let pressed = key.to_lowercase().chars().next().unwrap_or(' ');
        if let Some(index) = TILE_KEY_ROW.iter().position(|c| *c == pressed) {
            let free = free_tiles(&tiles_stored.get_value(), &placed.get_untracked());
            if let Some(tile) = free.get(index) {
                ev.prevent_default();
                place_tile.run(*tile);
            }
        }
    });

    let any_wrong =
        move || show_result.get() && !writing_stored.get_value().is_correct(&placed.get());

    let error_line = move || {
        format!(
            "✗ {}",
            writing_stored
                .get_value()
                .placement_labels(&placed.get())
                .join(" + ")
        )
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
                class="relative mx-auto mt-2 w-full max-w-xs aspect-square border-2 border-[var(--fg-black)]"
            >
                // The placed tiles, drawn by their strokes in the place
                // and size they have inside the kanji.
                <svg
                    xmlns="http://www.w3.org/2000/svg"
                    viewBox="0 0 109 109"
                    class="absolute inset-0 w-full h-full text-[var(--fg-black)]"
                    data-testid="kanji-constructor-strokes"
                >
                    {move || {
                        let writing = writing_stored.get_value();
                        let shown = canvas_tiles(&writing, &placed.get(), show_result.get());
                        view! { <KanjiStrokePaths strokes=shown /> }
                    }}
                </svg>
                {zones_stored
                    .get_value()
                    .iter()
                    .enumerate()
                    .map(|(index, zone)| {
                        let zone_id = zone.id();
                        let style = zone_style(zone, index);
                        let writing_ref = writing_stored;
                        view! {
                            <button
                                type="button"
                                data-testid=format!("kanji-constructor-zone-{}", zone_id)
                                data-zone-index=index
                                data-zone-element=zone.element().map(String::from).unwrap_or_else(|| "?".to_string())
                                data-zone-state=move || zone_state(writing_ref.get_value().zone_correct(&placed.get())[index], show_result.get())
                                data-placed=move || placed.get()[index].is_some().to_string()
                                style=style
                                class=move || {
                                    let state = show_result.get().then(|| {
                                        writing_ref.get_value().zone_correct(&placed.get())[index]
                                    });
                                    format!("{ZONE_BASE}{}", zone_border(selected_zone.get() == index, state))
                                }
                                on:click=move |_| {
                                    if show_result.get_untracked() {
                                        return;
                                    }
                                    // A click on the selected zone takes its
                                    // tile back to the bank.
                                    if selected_zone.get_untracked() == index
                                        && placed.get_untracked()[index].is_some()
                                    {
                                        unplace.run(index);
                                    } else {
                                        selected_zone.set(index);
                                    }
                                }
                            >
                                <span class="sr-only">{format!("{} {}", i18n.get_keys().lesson().radicals().inner(), index + 1)}</span>
                            </button>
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
                        let tile = tile.clone();
                        view! {
                            <button
                                type="button"
                                data-testid=format!("kanji-constructor-tile-{}", tile_index)
                                data-tile-element=tile.label()
                                class="h-16 border-2 border-[var(--fg-black)] p-1 transition-opacity disabled:opacity-30"
                                disabled=move || show_result.get() || !free_tiles_now().contains(&tile_index)
                                on:click=move |_| place_tile.run(tile_index)
                            >
                                <KanjiTileGlyph
                                    strokes=tile.strokes.clone()
                                    frame=tile.frame
                                    class="w-full h-full"
                                />
                            </button>
                        }
                    })
                    .collect::<Vec<_>>()}
            </div>
        </LessonCardShell>
    }
}
