//! Onboarding actions: one callback factory per user intent — intro
//! username save, skip, start import, scoring finish. The async
//! flows live with their callback (skip_action, import_action);
//! the shared save-error toast is save_error_toast.

mod finish_action;
mod import_action;
mod intro_username;
mod save_error_toast;
mod skip_action;

pub(super) use finish_action::create_on_finish_callback;
pub(super) use import_action::create_on_start_import_callback;
pub(super) use intro_username::create_save_intro_username_callback;
pub(super) use skip_action::create_on_skip_callback;
