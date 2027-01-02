//! Visual-viewport tracking for open modals: publish the visible
//! height as `--modal-vv-height` on `:root` (uwuwu#1873) while at
//! least one modal is open, refcounted so the last closer clears it.
//!
//! Installed by the `is_open` transition and removed by the Effect
//! cleanup on close/unmount, so always-mounted closed instances
//! carry no listeners and write nothing while closed.

use leptos::prelude::*;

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

/// Number of Modal instances currently holding visualViewport tracking
/// (mirrors the scroll-lock refcount idiom in `utils::scroll_lock`). The
/// `--modal-vv-height` variable is document-global, so only the last
/// closing instance may clear it — an earlier closer must not roll the
/// cap back to plain `dvh` while a sibling modal is still open (exactly
/// the keyboard-overlay case the variable exists for).
#[cfg(target_arch = "wasm32")]
static VV_OPEN_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Releases one open slot; clears the variable when the last holder
/// releases. Saturating: an unbalanced release never underflows.
#[cfg(target_arch = "wasm32")]
fn release_vv_open_slot() {
    use std::sync::atomic::Ordering;

    let current = VV_OPEN_COUNT.load(Ordering::SeqCst);
    if current == 0 {
        return;
    }
    if current == 1 {
        if VV_OPEN_COUNT
            .compare_exchange(1, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            clear_modal_vv_height();
        }
        return;
    }
    VV_OPEN_COUNT.fetch_sub(1, Ordering::SeqCst);
}

/// Tracks the visual viewport only while this Modal is OPEN (uwuwu#1873,
/// lifecycle fixed per result review): installed by the `is_open`
/// transition, removed by the Effect cleanup on close/unmount, so the
/// many always-mounted closed instances (per-card DeleteConfirmModal,
/// the root FeedbackModal) carry no listeners and write nothing to
/// `:root` while closed. Closures live in `StoredValue::new_local`
/// (the ConnectivityStore idiom): a bare `Closure<dyn Fn>` is not
/// Send/Sync and cannot be captured by the cleanup closure. Extracted
/// from `Modal` to keep the component's own complexity budget (qlty
/// function-complexity).
pub(super) fn track_visual_viewport_while_open(is_open: RwSignal<bool>) {
    Effect::new(move |_| {
        if !is_open.get() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            use std::sync::atomic::Ordering;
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

                VV_OPEN_COUNT.fetch_add(1, Ordering::SeqCst);
                let stored_closures = StoredValue::new_local(Some((on_resize, on_scroll)));
                let stored_ptrs = StoredValue::new_local(Some((resize_ptr, scroll_ptr)));
                on_cleanup(move || {
                    if let Some((resize_ptr, scroll_ptr)) = stored_ptrs.get_value() {
                        let _ = vv.remove_event_listener_with_callback("resize", &resize_ptr);
                        let _ = vv.remove_event_listener_with_callback("scroll", &scroll_ptr);
                    }
                    stored_closures.set_value(None);
                    stored_ptrs.set_value(None);
                    release_vv_open_slot();
                });
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = is_open;
        }
    });
}
