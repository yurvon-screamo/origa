mod canvas_renderer;
mod event_handlers;
mod stroke_comparison;
mod svg_parser;

use super::{Button, ButtonVariant};
use crate::i18n::{t, use_i18n};
use crate::loaders::kanji_bundle_store::KanjiBundleType;
use canvas_renderer::redraw_canvas;
use leptos::ev::PointerEvent;
use leptos::html::Canvas;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use std::sync::{Arc, Mutex};
use svg_parser::parse_stroke_paths;
use web_sys::CanvasRenderingContext2d;

/// Logical drawing space (uwuwu#2253 slice 2): stroke comparison,
/// tolerance and line widths all live in these 320 units, unchanged.
pub(super) const LOGICAL_SIZE: u32 = 320;
/// Physical canvas buffer — twice the logical space, so the enlarged
/// lesson display (and retina detail display) stays sharp.
pub(super) const CANVAS_SIZE: u32 = 640;
/// Absolute buffer/logical factor installed on the context.
pub(super) const CANVAS_SCALE: f64 = CANVAS_SIZE as f64 / LOGICAL_SIZE as f64;
pub(super) const SVG_VIEWBOX_SIZE: f64 = 109.0;
pub(super) const SVG_SCALE: f64 = LOGICAL_SIZE as f64 / SVG_VIEWBOX_SIZE;
pub(super) const CANVAS_TOLERANCE: f64 = 25.0;
pub(super) const SUCCESS_THRESHOLD: f64 = 0.80;
pub(super) const SAMPLE_COUNT: usize = 21;

pub(super) const MIN_STROKE_POINTS: usize = 8;
pub(super) const STROKE_LINE_WIDTH: f64 = 12.0;
pub(super) const HINT_LINE_WIDTH: f64 = 4.0;
pub(super) const USER_LINE_WIDTH: f64 = 8.0;

#[derive(Clone, Default)]
pub(super) struct StrokeData {
    pub d: String,
}

#[derive(Clone, Default)]
struct DrawingState {
    points: Vec<(f64, f64)>,
    is_drawing: bool,
}

type CanvasContext = Arc<Mutex<Option<CanvasRenderingContext2d>>>;
type DrawingStateRef = Arc<Mutex<DrawingState>>;

/// Control/canvas ids hang off the mount prefix (`test_id` prop).
fn prefixed_test_id(test_id: &Signal<String>, suffix: &str) -> Option<String> {
    let val = test_id.get();
    if val.is_empty() {
        None
    } else {
        Some(format!("{val}{suffix}"))
    }
}

/// Clear (slice 1): back to the first stroke, completion and the
/// hint toggle reset, any in-flight draft discarded. The index
/// `update` forces the redraw effect even when already at 0 (the
/// draft-only row of the state table).
fn clear_drawing(
    state: &DrawingStateRef,
    has_draft: RwSignal<bool>,
    show_hint: RwSignal<bool>,
    is_completed: RwSignal<bool>,
    current_stroke_index: RwSignal<usize>,
) {
    if let Ok(mut guard) = state.lock() {
        guard.points.clear();
        guard.is_drawing = false;
    }
    has_draft.set(false);
    show_hint.set(false);
    is_completed.set(false);
    current_stroke_index.update(|idx| *idx = 0);
}

#[component]
pub fn KanjiDrawingPractice(
    kanji: String,
    #[prop(optional)] on_complete: Option<Callback<()>>,
    /// Lesson-only exit (uwuwu#2253 slice 1): no prop, no Skip button.
    /// The caller owns the transition (the writing card flips to the
    /// answer side, exactly like a completed drawing).
    #[prop(optional)]
    on_skip: Option<Callback<()>>,
    /// Enlarged display (slice 2): only the lesson writing card
    /// passes `true`; the kanji detail page keeps the 320px display.
    #[prop(optional, default = false)]
    large: bool,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    let i18n = use_i18n();
    let svg_content = LocalResource::new(move || {
        let encoded = urlencoding::encode(&kanji);
        let path = format!("kanji_animations/{}.svg", encoded);
        let kanji_str = kanji.clone();
        async move {
            // Shared art path (#540): JLPT bundles → availability gates →
            // CDN fallback — a kanji without CDN art produces no doomed
            // request instead of a per-mount 404.
            crate::loaders::kanji_art_manifest::fetch_kanji_art_svg(
                KanjiBundleType::Animations,
                &kanji_str,
                &path,
            )
            .await
        }
    });

    let strokes = RwSignal::new(Vec::<StrokeData>::new());
    let current_stroke_index = RwSignal::new(0usize);
    let is_completed = RwSignal::new(false);
    let load_error = RwSignal::new(false);
    // Slice 1 control state: the hint toggle (show every remaining
    // stroke solid) and whether a draft stroke is in flight without
    // any completed stroke yet (Clear must be live for a draft too).
    let show_hint = RwSignal::new(false);
    let has_draft = RwSignal::new(false);
    let canvas_ref: NodeRef<Canvas> = NodeRef::new();
    let drawing_state: DrawingStateRef = Arc::new(Mutex::new(DrawingState::default()));
    let ctx_storage: CanvasContext = Arc::new(Mutex::new(None));
    let ctx_storage_clone = ctx_storage.clone();
    Effect::new(move |_| match svg_content.get() {
        Some(Some(svg)) => {
            let parsed = parse_stroke_paths(&svg);
            if parsed.is_empty() {
                load_error.set(true);
            } else {
                strokes.set(parsed);
                current_stroke_index.set(0);
                is_completed.set(false);
                load_error.set(false);
                show_hint.set(false);
                has_draft.set(false);
            }
        },
        Some(None) => {
            load_error.set(true);
        },
        None => {},
    });
    Effect::new(move |_| {
        let canvas = canvas_ref.get()?;
        let canvas: web_sys::HtmlCanvasElement = canvas.unchecked_into();
        let ctx = canvas
            .get_context("2d")
            .ok()?
            .and_then(|v| v.dyn_into::<CanvasRenderingContext2d>().ok())?;
        // Track the completion/hint flags so toggling the hint or
        // finishing redraws without an index change.
        let _ = is_completed.get();
        redraw_canvas(
            &ctx,
            &strokes.get(),
            current_stroke_index.get(),
            CANVAS_SIZE,
            show_hint.get(),
        );
        ctx_storage_clone.lock().ok()?.replace(ctx);
        Some(())
    });
    let handle_pointer_down = {
        let state = drawing_state.clone();
        let ctx_store = ctx_storage.clone();
        move |ev: PointerEvent| {
            // Draft flag only when a draft actually began (art
            // resolved and context present) — a press on the loading
            // canvas must not enable Clear (state table, slice 1).
            let art_ready = !strokes.get_untracked().is_empty();
            let started =
                event_handlers::on_pointer_down(ev, &canvas_ref, &ctx_store, &state, art_ready);
            if started {
                has_draft.set(true);
            }
        }
    };
    let handle_pointer_move = {
        let state = drawing_state.clone();
        let ctx_store = ctx_storage.clone();
        move |ev: PointerEvent| {
            event_handlers::on_pointer_move(ev, &canvas_ref, &ctx_store, &state);
        }
    };
    let handle_pointer_up = {
        let state = drawing_state.clone();
        let ctx_store = ctx_storage.clone();
        let completion = event_handlers::StrokeCompletionState {
            strokes,
            current_stroke_index,
            is_completed,
            show_hint,
            on_complete,
        };
        move |_| {
            event_handlers::on_pointer_up(&state, &ctx_store, &completion);
            // The draft points are consumed by on_pointer_up in every
            // branch (success, failure, too short) — Clear fall-back
            // to the completed-stroke state from here on.
            has_draft.set(false);
        }
    };
    let handle_pointer_leave = handle_pointer_up.clone();

    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    let test_id_canvas = move || {
        let val = test_id.get();
        if val.is_empty() {
            None
        } else {
            Some(format!("{}-canvas", val))
        }
    };

    let test_id_progress = move || {
        let val = test_id.get();
        if val.is_empty() {
            None
        } else {
            Some(format!("{}-progress", val))
        }
    };

    // Pre-built callbacks: the view children closure must stay `Fn`,
    // so it can only copy these out, never move a closure in. The
    // bodies live in `clear_drawing` / the toggle below — keeping
    // KanjiDrawingPractice itself under the complexity threshold
    // (review round for #2253).
    let on_clear_click = {
        let state = drawing_state.clone();
        Callback::new(move |_: leptos::ev::MouseEvent| {
            clear_drawing(
                &state,
                has_draft,
                show_hint,
                is_completed,
                current_stroke_index,
            );
        })
    };
    let on_hint_click = Callback::new(move |_: leptos::ev::MouseEvent| {
        show_hint.update(|on| *on = !*on);
    });
    let on_skip_click = on_skip.map(|cb| {
        Callback::new(move |_: leptos::ev::MouseEvent| {
            cb.run(());
        })
    });

    view! {
        <div class="kanji-drawing-container" data-testid=test_id_val>
            {move || {
                // Error keeps the centered flow layout. The canvas stays
                // mounted (empty paper) as before.
                load_error.get().then(|| {
                    view! {
                        <div class="kanji-drawing-error" data-testid=test_id_progress>
                            {t!(i18n, kanji_page.animation_unavailable)}
                        </div>
                    }
                        .into_any()
                })
            }}
            // Slice 1: the instruction line above the canvas — hidden
            // only in the error branch, where the error text replaces it.
            <Show when=move || !load_error.get()>
                <div class="kanji-drawing-instruction">
                    {t!(i18n, kanji_page.drawing_instruction)}
                </div>
            </Show>
            // The canvas is a direct child of the container: the old
            // wrapper div existed only as the positioning context for a
            // decorative ::after shadow that never rendered (see
            // .kanji-drawing-canvas in input.css). The stroke-progress
            // label that used to overlay the corner was removed at the
            // owner's request (11.11 — on wide viewports the canvas box
            // is invisible against the card, so the chip read as a
            // floating label in empty space).
            <canvas
                node_ref={canvas_ref}
                width={CANVAS_SIZE}
                height={CANVAS_SIZE}
                data-testid=test_id_canvas
                class=move || {
                    let mut class = if large {
                        "kanji-drawing-canvas kanji-drawing-canvas--large"
                    } else {
                        "kanji-drawing-canvas"
                    }
                    .to_string();
                    if is_completed.get() {
                        class.push_str(" pointer-events-none");
                    }
                    class
                }
                on:pointerdown={handle_pointer_down}
                on:pointermove={handle_pointer_move}
                on:pointerup={handle_pointer_up}
                on:pointerleave={handle_pointer_leave}
            />
            // Slice 1 controls under the canvas: unavailability is the
            // `disabled` attribute, never hiding (state table in the
            // task plan) — except the error branch, where Clear/Hint
            // have nothing to act on and Skip is the only way out.
            <div class="kanji-drawing-controls">
                <Show when=move || !load_error.get()>
                    <DrawingControls
                        test_id=test_id
                        clear_disabled=Signal::derive(move || {
                            current_stroke_index.get() == 0 && !has_draft.get()
                        })
                        hint_disabled=Signal::derive(move || {
                            strokes.get().is_empty() || is_completed.get()
                        })
                        hint_on=Signal::derive(move || show_hint.get())
                        on_clear=on_clear_click
                        on_hint=on_hint_click
                    />
                </Show>
                {on_skip_click.map(|cb| {
                    view! {
                        <Button
                            variant=Signal::derive(|| ButtonVariant::Default)
                            test_id=Signal::derive(move || {
                                prefixed_test_id(&test_id, "-skip-btn").unwrap_or_default()
                            })
                            on_click=cb
                        >
                            {t!(i18n, kanji_page.drawing_skip)}
                        </Button>
                    }
                    .into_any()
                })}
            </div>
        </div>
    }
}

/// Clear/Hint row (slice 1) as its own component: keeping the two
/// buttons, their derived variants and ids out of
/// `KanjiDrawingPractice` holds that function under the complexity
/// threshold (result-review finding for #2253). Unavailability is
/// `disabled`, never hiding — the parent only unmounts the row in
/// the error branch, where neither button has anything to act on.
#[component]
fn DrawingControls(
    #[prop(into)] test_id: Signal<String>,
    #[prop(into)] clear_disabled: Signal<bool>,
    #[prop(into)] hint_disabled: Signal<bool>,
    #[prop(into)] hint_on: Signal<bool>,
    on_clear: Callback<leptos::ev::MouseEvent>,
    on_hint: Callback<leptos::ev::MouseEvent>,
) -> impl IntoView {
    let i18n = use_i18n();
    view! {
        <>
            <Button
                variant=Signal::derive(|| ButtonVariant::Default)
                test_id=Signal::derive(move || {
                    prefixed_test_id(&test_id, "-clear-btn").unwrap_or_default()
                })
                disabled=clear_disabled
                on_click=on_clear
            >
                {t!(i18n, kanji_page.drawing_clear)}
            </Button>
            <Button
                variant=Signal::derive(move || {
                    if hint_on.get() {
                        ButtonVariant::Olive
                    } else {
                        ButtonVariant::Default
                    }
                })
                test_id=Signal::derive(move || {
                    prefixed_test_id(&test_id, "-hint-btn").unwrap_or_default()
                })
                disabled=hint_disabled
                on_click=on_hint
            >
                {t!(i18n, kanji_page.drawing_hint)}
            </Button>
        </>
    }
}
