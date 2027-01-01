//! Part of `onboarding_actions.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Surfaces a failed sync checkpoint (skip / import) as an error toast. The
/// save itself hard-blocked navigation, so the user stays on the step with
/// the button re-enabled — the toast explains why nothing happened and the
/// retry is a plain re-click.
pub(crate) fn show_save_error_toast(toasts: RwSignal<Vec<ToastData>>, i18n: I18nContext<Locale>) {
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
