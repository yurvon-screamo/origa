// Landing Umami click queue (uwuwu#2594 D-class, ADR-054 §5).
//
// The landing is SSR without hydration, so its declarative
// `data-umami-event` anchors have no Rust handlers to fire a
// programmatic `umami.track()` from. The tracker script itself loads
// with `defer` (see app.rs), so a click landing before
// `window.umami.track` exists is lost: the tracker never sees it and
// the navigation that follows leaves the page. This capture listener
// closes that window: while the tracker is absent, clicks on
// `[data-umami-event]` elements are queued on the page and flushed by
// polling once `window.umami.track` appears. When the tracker is
// already ready the listener does nothing — the tracker sends the
// event itself, so there are no duplicates (the readiness check and
// the enqueue are atomic within the single JS thread).
//
// Bound mirrors the app pending flusher (`origa_ui/src/core/analytics.rs`
// PENDING_FLUSH_INTERVAL_MS / PENDING_FLUSH_MAX_TRIES): 50 x 200 ms =
// 10 s, then the queue is discarded. Gate G of uwuwu#2594 did not take
// the measured-bound branch, so the landing copies the app's current
// constants. Accepted remainder (ADR-054 §5 best-effort): a click that
// navigates the same tab away before the tracker is ready can still
// lose the event — navigation is never delayed for analytics.
(function () {
  var INTERVAL_MS = 200;
  var MAX_TRIES = 50;
  if (window.__umami_landing_queue_installed) return;
  window.__umami_landing_queue_installed = true;
  var queue = [];
  var timer = null;
  var tries = 0;

  function trackerReady() {
    return !!(
      window.umami && typeof window.umami.track === "function"
    );
  }

  function flush() {
    var pending = queue.splice(0, queue.length);
    for (var i = 0; i < pending.length; i++) {
      try {
        window.umami.track(pending[i]);
      } catch (e) {}
    }
  }

  function ensurePolling() {
    if (timer !== null) return;
    tries = 0;
    timer = setInterval(function () {
      tries++;
      if (trackerReady()) {
        clearInterval(timer);
        timer = null;
        flush();
        return;
      }
      if (tries >= MAX_TRIES) {
        clearInterval(timer);
        timer = null;
        queue.length = 0;
      }
    }, INTERVAL_MS);
  }

  document.addEventListener(
    "click",
    function (event) {
      if (trackerReady()) return;
      var target = event.target;
      var el =
        target && typeof target.closest === "function"
          ? target.closest("[data-umami-event]")
          : null;
      if (!el) return;
      var name = el.getAttribute("data-umami-event");
      if (!name) return;
      queue.push(name);
      ensurePolling();
    },
    true,
  );
})();
