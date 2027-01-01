//! Part of `modal.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
pub(crate) fn track_visual_viewport_while_open(is_open: RwSignal<bool>) {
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
