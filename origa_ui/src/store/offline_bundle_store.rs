use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use std::fmt;
use std::str::FromStr;

use crate::loaders::precache_loader::PreCacheProgress;

const CARD_CACHE_STATE_KEY: &str = "__origa_card_cache_state__";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CardCacheState {
    Idle,
    Running,
    Complete,
}

impl fmt::Display for CardCacheState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CardCacheState::Idle => write!(f, "Idle"),
            CardCacheState::Running => write!(f, "Running"),
            CardCacheState::Complete => write!(f, "Complete"),
        }
    }
}

impl FromStr for CardCacheState {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Idle" => Ok(CardCacheState::Idle),
            "Running" => Ok(CardCacheState::Running),
            "Complete" => Ok(CardCacheState::Complete),
            _ => Err(()),
        }
    }
}

/// Manages card cache state. Bundle download state is managed locally
/// in OfflineBundleCard since it's only needed in the profile page.
#[derive(Clone)]
pub struct OfflineBundleStore {
    pub card_cache_state: RwSignal<CardCacheState>,
    pub card_cache_progress: RwSignal<PreCacheProgress>,
    /// A lesson is mounted (uwuwu#3486): the background pre-cache queue
    /// drops to one request so the card on screen keeps the connection pool.
    pub lesson_active: RwSignal<bool>,
}

impl OfflineBundleStore {
    fn load_state() -> CardCacheState {
        LocalStorage::get::<String>(CARD_CACHE_STATE_KEY)
            .ok()
            .and_then(|s| s.parse::<CardCacheState>().ok())
            .unwrap_or_else(|| {
                tracing::warn!("Failed to load card cache state from LocalStorage, starting fresh");
                CardCacheState::Idle
            })
    }

    fn save_state(state: CardCacheState) {
        if let Err(e) = LocalStorage::set(CARD_CACHE_STATE_KEY, state.to_string()) {
            tracing::warn!(error = %e, "Failed to save card cache state to LocalStorage");
        }
    }

    pub fn new() -> Self {
        let mut initial_state = Self::load_state();
        // A `Running` state from a previous page context cannot have a live
        // task behind it: reloads and closed tabs kill `spawn_local` work.
        if initial_state == CardCacheState::Running {
            tracing::warn!("Stale Running card cache state found, resetting to Idle");
            initial_state = CardCacheState::Idle;
            Self::save_state(initial_state);
        }
        Self {
            card_cache_state: RwSignal::new(initial_state),
            card_cache_progress: RwSignal::new(PreCacheProgress::default()),
            lesson_active: RwSignal::new(false),
        }
    }

    pub fn set_card_cache_state(&self, state: CardCacheState) {
        self.card_cache_state.set(state);
        Self::save_state(state);
    }
}

impl Default for OfflineBundleStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_cache_state_display_and_fromstr() {
        assert_eq!(CardCacheState::Idle.to_string(), "Idle");
        assert_eq!(CardCacheState::Running.to_string(), "Running");
        assert_eq!(CardCacheState::Complete.to_string(), "Complete");

        assert_eq!("Idle".parse::<CardCacheState>(), Ok(CardCacheState::Idle));
        assert_eq!(
            "Running".parse::<CardCacheState>(),
            Ok(CardCacheState::Running)
        );
        assert_eq!(
            "Complete".parse::<CardCacheState>(),
            Ok(CardCacheState::Complete)
        );

        assert_eq!("invalid".parse::<CardCacheState>(), Err(()));
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)] // helpers of a WASM test module sit outside `#[test]` bodies
    use super::*;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn clear_state() {
        LocalStorage::delete(CARD_CACHE_STATE_KEY);
    }

    fn stored_state() -> Option<String> {
        LocalStorage::get::<String>(CARD_CACHE_STATE_KEY).ok()
    }

    #[wasm_bindgen_test]
    fn stale_running_state_is_reset_to_idle_on_creation() {
        // Arrange
        clear_state();
        LocalStorage::set(CARD_CACHE_STATE_KEY, "Running").expect("seed stale Running");

        // Act
        let store = OfflineBundleStore::new();

        // Assert
        assert_eq!(store.card_cache_state.get(), CardCacheState::Idle);
        assert_eq!(stored_state().as_deref(), Some("Idle"));
        clear_state();
    }

    #[wasm_bindgen_test]
    fn complete_state_survives_store_creation() {
        // Arrange
        clear_state();
        LocalStorage::set(CARD_CACHE_STATE_KEY, "Complete").expect("seed Complete");

        // Act
        let store = OfflineBundleStore::new();

        // Assert
        assert_eq!(store.card_cache_state.get(), CardCacheState::Complete);
        assert_eq!(stored_state().as_deref(), Some("Complete"));
        clear_state();
    }

    #[wasm_bindgen_test]
    fn idle_state_survives_store_creation() {
        // Arrange
        clear_state();
        LocalStorage::set(CARD_CACHE_STATE_KEY, "Idle").expect("seed Idle");

        // Act
        let store = OfflineBundleStore::new();

        // Assert
        assert_eq!(store.card_cache_state.get(), CardCacheState::Idle);
        assert_eq!(stored_state().as_deref(), Some("Idle"));
        clear_state();
    }

    #[wasm_bindgen_test]
    fn stale_running_is_reset_on_every_store_creation() {
        // Arrange — a `Running` value is left before each construction, as
        // when a page context dies mid-precache
        clear_state();
        LocalStorage::set(CARD_CACHE_STATE_KEY, "Running").expect("seed first stale Running");
        let first = OfflineBundleStore::new();
        LocalStorage::set(CARD_CACHE_STATE_KEY, "Running").expect("seed second stale Running");

        // Act
        let second = OfflineBundleStore::new();

        // Assert — the reset is not a one-shot latch: both reads start from
        // Idle, and the healed value is persisted
        assert_eq!(first.card_cache_state.get(), CardCacheState::Idle);
        assert_eq!(second.card_cache_state.get(), CardCacheState::Idle);
        assert_eq!(stored_state().as_deref(), Some("Idle"));
        clear_state();
    }

    #[wasm_bindgen_test]
    fn unparseable_state_falls_back_to_idle_without_crashing() {
        // Arrange — a valid JSON string holding a value outside the enum,
        // e.g. written by another version of the app
        clear_state();
        LocalStorage::set(CARD_CACHE_STATE_KEY, "not-a-state").expect("seed corrupt state");

        // Act
        let store = OfflineBundleStore::new();

        // Assert — the startup pipeline may start pre-cache instead of
        // stalling on an unknown state
        assert_eq!(store.card_cache_state.get(), CardCacheState::Idle);
        clear_state();
    }
}
