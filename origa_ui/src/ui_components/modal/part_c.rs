//! Part of `modal.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Publishes the visual viewport height as `--modal-vv-height` (px) on
/// `:root` so `.modal-content` can cap itself to the *visible* area
/// (uwuwu#1873). The soft keyboard on iOS/WebKit overlays the layout
/// viewport without shrinking `dvh`; `visualViewport.height` is the only
/// signal that tracks what is actually visible.
#[cfg(target_arch = "wasm32")]
pub(crate) fn document_root_style() -> Option<web_sys::CssStyleDeclaration> {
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
/// Releases one open slot; clears the variable when the last holder
/// releases. Saturating: an unbalanced release never underflows.
#[cfg(target_arch = "wasm32")]
pub(crate) fn release_vv_open_slot() {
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
