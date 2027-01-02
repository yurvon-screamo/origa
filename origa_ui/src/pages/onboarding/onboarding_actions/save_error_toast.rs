//! The save-error toast: one error toast at a time, fresh id per push
//! (the container keys by id — a reused id would keep the old timer).

use std::sync::atomic::{AtomicUsize, Ordering};

use leptos::prelude::*;
use leptos_i18n::I18nContext;

use crate::i18n::Locale;
use crate::ui_components::{ToastData, ToastType};

/// Sequence for save-error toast ids. Every push takes a fresh id: the
/// `ToastContainer` renders through `<For key=toast.id>`, so reusing an id
/// would leave the FIRST toast node (with its own auto-dismiss timer) in
/// charge — a quick retry would get the leftover window instead of a fresh
/// one. At most one error toast exists at a time regardless: the push
/// retains out every previous error toast first.
static SAVE_ERROR_TOAST_SEQ: AtomicUsize = AtomicUsize::new(0);

/// Surfaces a failed sync checkpoint (skip / import) as an error toast. The
/// save itself hard-blocked navigation, so the user stays on the step with
/// the button re-enabled — the toast explains why nothing happened and the
/// retry is a plain re-click.
pub(super) fn show_save_error_toast(toasts: RwSignal<Vec<ToastData>>, i18n: I18nContext<Locale>) {
    toasts.update(|t| {
        t.retain(|toast| toast.toast_type != ToastType::Error);
        let id = SAVE_ERROR_TOAST_SEQ.fetch_add(1, Ordering::Relaxed);
        t.push(ToastData {
            id,
            toast_type: ToastType::Error,
            title: i18n
                .get_keys_untracked()
                .onboarding()
                .save_error()
                .title()
                .inner()
                .to_string(),
            message: i18n
                .get_keys_untracked()
                .onboarding()
                .save_error()
                .message()
                .inner()
                .to_string(),
            // None = inherit the ToastContainer's duration — a single source
            // of truth for how long onboarding error toasts stay visible.
            duration_ms: None,
            closable: true,
        });
    });
}
