//! Part of `content.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Consumes the lesson-exit handoff with a bounded wait: the lesson screen's
/// parallel read usually lands within milliseconds, so the stats paint on
/// the first home render instead of after a second full read. Empty handoff
/// takes the fast path immediately (the common mount). On timeout the
/// handoff is cleared — no residue may paint stale stats on a later mount —
/// and the caller falls back to its own read.
pub(crate) async fn take_handoff_bounded() -> Option<origa::domain::User> {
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
