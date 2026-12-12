use super::{
    CANVAS_SCALE, CANVAS_SIZE, CanvasContext, DrawingStateRef, LOGICAL_SIZE, MIN_STROKE_POINTS,
    StrokeData, USER_LINE_WIDTH,
};
use crate::ui_components::kanji_drawing::canvas_renderer::{get_user_color, redraw_canvas};
use crate::ui_components::kanji_drawing::stroke_comparison::is_stroke_similar;
use leptos::ev::PointerEvent;
use leptos::html::Canvas;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use web_sys::CanvasRenderingContext2d;

#[derive(Clone)]
pub(super) struct StrokeCompletionState {
    pub strokes: RwSignal<Vec<StrokeData>>,
    pub current_stroke_index: RwSignal<usize>,
    pub is_completed: RwSignal<bool>,
    pub show_hint: RwSignal<bool>,
    pub on_complete: Option<Callback<()>>,
}

/// Maps client (screen) coordinates into the canvas logical space
/// (uwuwu#2253 slice 2): the displayed size rarely equals the buffer
/// (large lesson display, narrow phones), so raw client-minus-rect
/// offsets drift from the 320-unit logical space the stroke
/// comparison works in. Pure function — covered by a native unit
/// test without a browser.
pub(super) fn client_to_logical(
    client_x: f64,
    client_y: f64,
    rect_left: f64,
    rect_top: f64,
    rect_width: f64,
    rect_height: f64,
) -> (f64, f64) {
    if rect_width <= 0.0 || rect_height <= 0.0 {
        return (0.0, 0.0);
    }
    let logical = LOGICAL_SIZE as f64;
    (
        (client_x - rect_left) * logical / rect_width,
        (client_y - rect_top) * logical / rect_height,
    )
}

fn extract_point(ev: &PointerEvent, canvas: &web_sys::HtmlCanvasElement) -> (f64, f64) {
    let rect = canvas.get_bounding_client_rect();
    // `as f64` (not `f64::from`): on the wasm target client_x() is
    // already f64 — clippy's useless-conversion gate fires there,
    // while the host stub returns i32. The allow mirrors the
    // pre-#2253 form of this very conversion.
    #[allow(clippy::unnecessary_cast)]
    let client_x = ev.client_x() as f64;
    #[allow(clippy::unnecessary_cast)]
    let client_y = ev.client_y() as f64;
    client_to_logical(
        client_x,
        client_y,
        rect.left(),
        rect.top(),
        rect.width(),
        rect.height(),
    )
}

fn get_canvas_ctx(
    canvas_ref: &NodeRef<Canvas>,
    ctx_store: &CanvasContext,
) -> Option<(web_sys::HtmlCanvasElement, CanvasRenderingContext2d)> {
    let canvas = canvas_ref.get()?;
    let canvas: web_sys::HtmlCanvasElement = canvas.unchecked_into();
    let ctx_guard = ctx_store.lock().ok()?;
    let ctx = ctx_guard.as_ref()?.clone();
    Some((canvas, ctx))
}

/// Starts a draft stroke and reports whether one actually began.
/// `art_ready` is false while the strokes have not resolved (or
/// failed to): a press on the nevertheless-mounted empty canvas
/// must not start a draft — the caller drives the Clear button's
/// draft row from this return value.
pub(super) fn on_pointer_down(
    ev: PointerEvent,
    canvas_ref: &NodeRef<Canvas>,
    ctx_store: &CanvasContext,
    state: &DrawingStateRef,
    art_ready: bool,
) -> bool {
    if !art_ready {
        return false;
    }
    let Some((canvas, ctx)) = get_canvas_ctx(canvas_ref, ctx_store) else {
        return false;
    };
    let (x, y) = extract_point(&ev, &canvas);
    let mut state = state.lock().ok();
    let Some(ref mut state) = state else {
        return false;
    };
    state.points = vec![(x, y)];
    state.is_drawing = true;
    // Same absolute factor `redraw_canvas` installs (slice 2): the
    // draft stroke draws in logical coordinates even before the
    // first redraw-effects run.
    let _ = ctx.set_transform(CANVAS_SCALE, 0.0, 0.0, CANVAS_SCALE, 0.0, 0.0);
    ctx.set_line_width(USER_LINE_WIDTH);
    ctx.set_stroke_style_str(&get_user_color());
    ctx.set_line_cap("round");
    ctx.set_line_join("round");
    ctx.begin_path();
    ctx.move_to(x, y);
    true
}

pub(super) fn on_pointer_move(
    ev: PointerEvent,
    canvas_ref: &NodeRef<Canvas>,
    ctx_store: &CanvasContext,
    state: &DrawingStateRef,
) {
    {
        let state_guard = state.lock().ok();
        let Some(ref state_guard) = state_guard else {
            return;
        };
        if !state_guard.is_drawing {
            return;
        }
    }
    let Some((canvas, ctx)) = get_canvas_ctx(canvas_ref, ctx_store) else {
        return;
    };
    let (x, y) = extract_point(&ev, &canvas);
    {
        let mut state_guard = state.lock().ok();
        let Some(ref mut state_guard) = state_guard else {
            return;
        };
        state_guard.points.push((x, y));
    }
    ctx.line_to(x, y);
    ctx.stroke();
    ctx.begin_path();
    ctx.move_to(x, y);
}

pub(super) fn on_pointer_up(
    state: &DrawingStateRef,
    ctx_store: &CanvasContext,
    completion: &StrokeCompletionState,
) {
    let points: Vec<(f64, f64)> = {
        let mut state_guard = state.lock().ok();
        let Some(ref mut state_guard) = state_guard else {
            return;
        };
        state_guard.is_drawing = false;
        let pts = state_guard.points.clone();
        state_guard.points.clear();
        pts
    };
    if points.len() < MIN_STROKE_POINTS {
        completion.current_stroke_index.update(|_| {});
        return;
    }
    let stroke_list = completion.strokes.get();
    let current_idx = completion.current_stroke_index.get();
    if current_idx >= stroke_list.len() {
        return;
    }
    let current_stroke = &stroke_list[current_idx];
    if is_stroke_similar(&points, &current_stroke.d) {
        let next_idx = current_idx + 1;
        if next_idx >= stroke_list.len() {
            completion.current_stroke_index.set(next_idx);
            completion.is_completed.set(true);
            completion.show_hint.set(false);
            if let Some(cb) = &completion.on_complete {
                cb.run(());
            }
        } else {
            completion.current_stroke_index.set(next_idx);
        }
    } else if let Ok(ctx_guard) = ctx_store.lock()
        && let Some(ctx) = ctx_guard.as_ref()
    {
        redraw_canvas(
            ctx,
            &completion.strokes.get(),
            completion.current_stroke_index.get(),
            CANVAS_SIZE,
            completion.show_hint.get(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::client_to_logical;

    #[test]
    fn client_to_logical_identity_at_buffer_size() {
        // Displayed at the logical size: offsets pass through.
        assert_eq!(
            client_to_logical(60.0, 70.0, 10.0, 20.0, 320.0, 320.0),
            (50.0, 50.0)
        );
    }

    #[test]
    fn client_to_logical_scales_large_display_down() {
        // Lesson large display on desktop: 432 CSS px for 320 logical —
        // the centre of the rect is logical (160, 160), not (216, 216).
        assert_eq!(
            client_to_logical(216.0, 216.0, 0.0, 0.0, 432.0, 432.0),
            (160.0, 160.0)
        );
    }

    #[test]
    fn client_to_logical_scales_narrow_phone_up() {
        // The pre-existing narrow-phone drift: a 200px display must
        // still land in the 320-unit logical space.
        assert_eq!(
            client_to_logical(110.0, 120.0, 10.0, 20.0, 200.0, 200.0),
            (160.0, 160.0)
        );
    }

    #[test]
    fn client_to_logical_zero_rect_is_origin() {
        assert_eq!(
            client_to_logical(50.0, 50.0, 10.0, 10.0, 0.0, 0.0),
            (0.0, 0.0)
        );
    }
}
