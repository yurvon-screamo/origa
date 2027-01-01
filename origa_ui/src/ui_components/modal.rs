use leptos::prelude::*;
use leptos::task::spawn_local_scoped_with_cancellation;
use leptos_use::use_event_listener;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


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



