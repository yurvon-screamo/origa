//! Intro-step display-name save: fire-and-forget, read-modify-write
//! of the current profile (never a page-load snapshot).

use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::traits::UserRepository;
use origa::use_cases::USERNAME_MAX_CHARS;

/// Persists the display name entered on the intro step when the user moves on.
///
/// Fire-and-forget by design: the name is optional personalization, so a save
/// failure is logged and the user still proceeds (the profile page can fix the
/// name later). An empty input skips the save; an unchanged name skips the
/// write (one read still goes out to compare against the current profile).
///
/// Reads-modifies-writes the *current* profile rather than replaying a
/// snapshot captured at page load: the user can flip the language on this very
/// step, and a stale `native_language`/`daily_load` would silently roll the
/// choice back on the full-record save.
pub(in super::super) fn create_save_intro_username_callback(
    repository: crate::repository::HybridUserRepository,
    username: RwSignal<String>,
) -> Callback<()> {
    Callback::new(move |_: ()| {
        let name: String = username
            .get_untracked()
            .trim()
            .chars()
            .take(USERNAME_MAX_CHARS)
            .collect();
        if name.is_empty() {
            return;
        }

        let repo = repository.clone();
        spawn_local(async move {
            let Ok(Some(mut user)) = repo.get_current_user().await else {
                tracing::error!("Onboarding intro: get_current_user error");
                return;
            };
            if name == user.username() {
                return;
            }

            user.set_username(name);
            if let Err(e) = repo.save_sync(&user).await {
                tracing::error!("Failed to save username on onboarding intro: {:?}", e);
            }
        });
    })
}
