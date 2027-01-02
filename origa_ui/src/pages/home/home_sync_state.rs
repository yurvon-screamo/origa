//! Home sync freshness and stats-painter precedence.
//!
//! A sync that just succeeded makes the next pass redundant
//! (is_sync_fresh, zero requests); the painter tag stops a slow
//! init read from overwriting fresher sync-painted stats.

use std::collections::HashSet;

use crate::store::lesson_handoff::{
    POLL_DEADLINE_MS, POLL_STEP_MS, clear_handoff, has_handoff, take_handoff,
};

pub(super) const SYNC_FRESH_WINDOW_MS: u64 = 30_000;

/// Whether a completed sync is recent enough to skip the home mount's own.
/// Pure decision core of the freshness gate.
pub(super) fn is_sync_fresh(ms_since_last_sync: Option<u64>) -> bool {
    ms_since_last_sync.is_some_and(|ago| ago < SYNC_FRESH_WINDOW_MS)
}

/// Which component painted the home stats most recently. A sync-passed
/// snapshot is strictly fresher than an init-passed one (it is read after
/// the merge), so a slow init read finishing late must not overwrite it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StatsPainter {
    None,
    Init,
    Sync,
}

/// Init may paint only when the sync has not painted yet. `Init` re-applies
/// (impossible in practice — init runs once per mount) stays allowed.
pub(super) fn init_should_apply(painted_by: StatsPainter) -> bool {
    !matches!(painted_by, StatsPainter::Sync)
}

/// Consumes the lesson-exit handoff with a bounded wait: the lesson screen's
/// parallel read usually lands within milliseconds, so the stats paint on
/// the first home render instead of after a second full read. Empty handoff
/// takes the fast path immediately (the common mount). On timeout the
/// handoff is cleared — no residue may paint stale stats on a later mount —
/// and the caller falls back to its own read.
pub(super) async fn take_handoff_bounded() -> Option<origa::domain::User> {
    if !has_handoff() {
        return None;
    }
    let deadline = js_sys::Date::now() as u64 + POLL_DEADLINE_MS;
    loop {
        if let Some(user) = take_handoff() {
            return Some(user);
        }
        if js_sys::Date::now() as u64 >= deadline {
            clear_handoff();
            return None;
        }
        gloo_timers::future::TimeoutFuture::new(POLL_STEP_MS as u32).await;
    }
}

/// Whether any imported set belongs to the Irodori/JFT track. Users without
/// Irodori imports never trigger the readiness-card fetch: the card stays
/// hidden and no CDN request is made.
pub(super) fn has_irodori_imports(imported_sets: &HashSet<String>) -> bool {
    imported_sets.iter().any(|id| id.starts_with("irodori_"))
}
