use leptos::prelude::*;
use leptos::task::spawn_local_scoped_with_cancellation;
use leptos_use::use_event_listener;

/// Publishes the visual viewport height as `--modal-vv-height` (px) on
/// `:root` so `.modal-content` can cap itself to the *visible* area
/// (uwuwu#1873). The soft keyboard on iOS/WebKit overlays the layout
/// viewport without shrinking `dvh`; `visualViewport.height` is the only
/// signal that tracks what is actually visible.
#[cfg(target_arch = "wasm32")]
fn document_root_style() -> Option<web_sys::CssStyleDeclaration> {
    use wasm_bindgen::JsCast;

    let window = web_sys::window()?;
    let root = window
        .document()
        .and_then(|document| document.document_element())?
        .dyn_into::<web_sys::HtmlHtmlElement>()
        .ok()?;
    // Fully qualified: `leptos::prelude::ElementExt::style` (the signal
    // accessor) shadows the web-sys inherent method on HtmlHtmlElement.
    Some(web_sys::HtmlElement::style(&root))
}

#[cfg(target_arch = "wasm32")]
fn sync_modal_vv_height(vv: &web_sys::VisualViewport) {
    if let Some(style) = document_root_style() {
        let _ = style.set_property("--modal-vv-height", &format!("{}px", vv.height()));
    }
}

#[cfg(target_arch = "wasm32")]
fn clear_modal_vv_height() {
    if let Some(style) = document_root_style() {
        let _ = style.remove_property("--modal-vv-height");
    }
}

/// Installs the visualViewport listeners for one mounted Modal and
/// registers their removal (plus the `--modal-vv-height` reset) in
/// `on_cleanup`. Extracted from `Modal` to keep the component's own
/// complexity budget (qlty function-complexity).
#[cfg(target_arch = "wasm32")]
fn track_visual_viewport() {
    // visualViewport tracking (uwuwu#1873): mirror the visible height
    // into `--modal-vv-height` on resize/scroll while this Modal is
    // mounted; cleanup removes both listeners and the variable, so the
    // plain `dvh` cap applies whenever no modal is open. Closures live
    // in `StoredValue::new_local` (the ConnectivityStore idiom): a bare
    // `Closure<dyn Fn>` is not Send/Sync and cannot be captured by the
    // cleanup closure.
    use wasm_bindgen::closure::Closure;
    use web_sys::js_sys::Function;

    if let Some(vv) = web_sys::window().and_then(|window| window.visual_viewport()) {
        sync_modal_vv_height(&vv);

        let make_handler = || {
            Closure::wrap(Box::new(move |_ev: web_sys::Event| {
                if let Some(window) = web_sys::window() {
                    if let Some(vv) = window.visual_viewport() {
                        sync_modal_vv_height(&vv);
                    }
                }
            }) as Box<dyn Fn(web_sys::Event)>)
        };
        let on_resize = make_handler();
        let on_scroll = make_handler();
        let resize_ptr = Function::from(on_resize.as_ref().clone());
        let scroll_ptr = Function::from(on_scroll.as_ref().clone());
        let _ = vv.add_event_listener_with_callback("resize", &resize_ptr);
        let _ = vv.add_event_listener_with_callback("scroll", &scroll_ptr);

        let stored_closures = StoredValue::new_local(Some((on_resize, on_scroll)));
        let stored_ptrs = StoredValue::new_local(Some((resize_ptr, scroll_ptr)));
        on_cleanup(move || {
            if let Some((resize_ptr, scroll_ptr)) = stored_ptrs.get_value() {
                let _ = vv.remove_event_listener_with_callback("resize", &resize_ptr);
                let _ = vv.remove_event_listener_with_callback("scroll", &scroll_ptr);
            }
            stored_closures.set_value(None);
            stored_ptrs.set_value(None);
            clear_modal_vv_height();
        });
    }
}

#[component]
pub fn Modal(
    #[prop(optional)] is_open: RwSignal<bool>,
    #[prop(optional)] on_close: Option<Callback<leptos::ev::MouseEvent>>,
    #[prop(optional, into)] title: Signal<String>,
    #[prop(optional, into)] test_id: Signal<String>,
    /// When `true`, close paths (backdrop click, X, Escape) are ignored.
    /// Used by the feedback modal to protect an in-flight submission from
    /// being discarded mid-send.
    #[prop(optional, into, default = Signal::from(false))]
    block_close: Signal<bool>,
    /// Extra class for the modal box (additive, neutral for other callers;
    /// uwuwu#1800 uses it to scope the close-button axis fix).
    #[prop(optional, into)]
    class: Signal<String>,
    /// Pinned action bar rendered OUTSIDE the scrollable body (a sibling
    /// of `.modal-body`, inside `.modal-content`), по образцу Drawer.
    /// Use for Cancel/Submit rows that must stay reachable while long
    /// content scrolls. An inner `Show` that renders nothing leaves the
    /// wrapper empty, and `.modal-footer:empty` hides it entirely.
    #[prop(optional)]
    footer: Option<ChildrenFn>,
    children: ChildrenFn,
) -> impl IntoView {
    let children = StoredValue::new(children);
    let footer = StoredValue::new(footer);

    #[cfg(target_arch = "wasm32")]
    track_visual_viewport();
    let is_closing = RwSignal::new(false);
    let on_close_clone = on_close;

    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    let test_id_close = move || {
        let val = test_id.get();
        if val.is_empty() {
            None
        } else {
            Some(format!("{}-close", val))
        }
    };

    let test_id_backdrop = move || {
        let val = test_id.get();
        if val.is_empty() {
            None
        } else {
            Some(format!("{}-backdrop", val))
        }
    };

    let close_modal_anim = move |ev: leptos::ev::MouseEvent| {
        if block_close.get() {
            return;
        }
        is_closing.set(true);
        let is_open_clone = is_open;
        let on_close_inner = on_close_clone;
        let ev_clone = ev.clone();
        spawn_local_scoped_with_cancellation(async move {
            gloo_timers::future::TimeoutFuture::new(250).await;
            is_open_clone.set(false);
            is_closing.set(false);
            if let Some(on_close) = on_close_inner {
                on_close.run(ev_clone);
            }
        });
    };

    let cleanup = use_event_listener(
        document(),
        leptos::ev::keydown,
        move |ev: leptos::ev::KeyboardEvent| {
            if crate::utils::event_string_field(ev.as_ref(), "key") == "Escape" {
                if block_close.get() {
                    return;
                }
                is_closing.set(true);
                let is_open_clone = is_open;
                let on_close_inner = on_close_clone;
                spawn_local_scoped_with_cancellation(async move {
                    gloo_timers::future::TimeoutFuture::new(250).await;
                    is_open_clone.set(false);
                    is_closing.set(false);
                    if let Some(on_close) = on_close_inner {
                        if let Ok(ev) = leptos::ev::MouseEvent::new("click") {
                            on_close.run(ev);
                        }
                    }
                });
            }
        },
    );
    on_cleanup(move || drop(cleanup));

    let backdrop_class = move || {
        if is_closing.get() {
            "modal-backdrop anima-backdrop-exit"
        } else {
            "modal-backdrop anima-backdrop-enter"
        }
    };

    let modal_class = move || {
        let base = if is_closing.get() {
            "modal-content anima-modal-exit"
        } else {
            "modal-content anima-modal-enter"
        };
        let extra = class.get();
        if extra.trim().is_empty() {
            base.to_string()
        } else {
            format!("{base} {}", extra.trim())
        }
    };

    view! {
        <Show when=move || is_open.get()>
            <>
                <div
                    class=backdrop_class
                    on:click=close_modal_anim
                    data-testid=test_id_backdrop
                ></div>
                <div class=modal_class data-testid=test_id_val>
                    <div class="modal-header">
                        <div>
                            <h3 class="drawer-header">{move || title.get()}</h3>
                        </div>
                        <button
                            on:click=close_modal_anim
                            class="modal-close-btn"
                            data-testid=test_id_close
                        >
                            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                                <path d="M18 6L6 18M6 6l12 12" />
                            </svg>
                        </button>
                    </div>
                    <div class="modal-body">
                        {move || children.with_value(|c| c())}
                    </div>
                    {move || {
                        footer.with_value(|f| {
                            f.as_ref().map(|c| {
                                view! {
                                    <div class="modal-footer">
                                        {c()}
                                    </div>
                                }
                                .into_any()
                            })
                        })
                    }}
                </div>
            </>
        </Show>
    }
}
