//! Stroke tiles of a kanji (uwuwu #3481): the data of the components
//! dictionary drawn as SVG paths. One tile is a part of the glyph in the
//! place and size it has inside the kanji; the paths come verbatim from
//! KanjiVG (canvas 109×109).

use leptos::prelude::*;

/// Stroke width on the 109×109 canvas.
pub const TILE_STROKE_WIDTH: f32 = 3.0;

/// Space around a tile's frame inside its own view box, in canvas units.
const TILE_PADDING: f32 = 6.0;

/// View box `[x, y, w, h]` of a tile: its frame plus a padding, so a
/// stroke at the frame edge is not clipped.
pub(crate) fn tile_view_box(frame: [f32; 4]) -> [f32; 4] {
    let [x, y, w, h] = frame;
    let pad = TILE_PADDING;
    [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad]
}

/// A list of stroke paths as an unstyled SVG group: `fill` none, the
/// current color as the stroke, round caps and joins.
#[component]
pub fn KanjiStrokePaths(strokes: Vec<String>) -> impl IntoView {
    view! {
        <g fill="none" stroke="currentColor" stroke-width=TILE_STROKE_WIDTH stroke-linecap="round" stroke-linejoin="round">
            {strokes
                .into_iter()
                .map(|d| view! { <path d=d /> })
                .collect::<Vec<_>>()}
        </g>
    }
}

/// One tile drawn inside its own frame: the SVG scales the view box of
/// the tile to the size the caller gives the element through `class`.
#[component]
pub fn KanjiTileGlyph(
    strokes: Vec<String>,
    frame: [f32; 4],
    #[prop(into)] class: String,
    #[prop(optional)] test_id: Option<&'static str>,
) -> impl IntoView {
    let [x, y, w, h] = tile_view_box(frame);
    let view_box = format!("{x} {y} {w} {h}");
    view! {
        <svg
            xmlns="http://www.w3.org/2000/svg"
            viewBox=view_box
            class=class
            data-testid=test_id
            aria-hidden="true"
        >
            <KanjiStrokePaths strokes />
        </svg>
    }
}
