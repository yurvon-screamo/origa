import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

/**
 * Behavioural pin for the landing Umami click queue (uwuwu#2594
 * D-class, ADR-054 §5): `origa_landing/src/umami_queue.js` executes in
 * a vm with fake window/document/timers. The SSR pin in
 * `origa_landing/tests/umami_events.rs` only proves the script is
 * served; capture -> queue -> flush-exactly-once, the no-dup rule for
 * an already-ready tracker, and the per-entry 60s give-up bound are pinned
 * here (precedent: telemetry-contour-contract.test.ts reading repo
 * files from the unit contour).
 */
const script = readFileSync(
  new URL("../origa_landing/src/umami_queue.js", import.meta.url),
  "utf8",
);

interface FakeElement {
  closest: (selector: string) => FakeElement | null;
  getAttribute: (name: string) => string | null;
}

function umamiElement(name: string): FakeElement {
  const el: FakeElement = {
    closest: (selector) => (selector === "[data-umami-event]" ? el : null),
    getAttribute: (attr) => (attr === "data-umami-event" ? name : null),
  };
  return el;
}

interface Harness {
  click: (target: FakeElement) => void;
  tick: () => void;
  advance: (ms: number) => void;
  trackCalls: string[];
  installTracker: () => void;
  intervalCount: () => number;
}

function harness(): Harness {
  const trackCalls: string[] = [];
  const intervals = new Map<number, () => void>();
  let nextId = 1;
  let clickHandler: ((event: { target: FakeElement }) => void) | undefined;
  let fakeNow = 1_700_000_000_000;

  const windowObj: Record<string, unknown> = {};
  const sandbox: Record<string, unknown> = {
    window: windowObj,
    document: {
      addEventListener: (
        _type: string,
        handler: (event: { target: FakeElement }) => void,
      ) => {
        clickHandler = handler;
      },
    },
    setInterval: (fn: () => void) => {
      const id = nextId++;
      intervals.set(id, fn);
      return id;
    },
    clearInterval: (id: number) => {
      intervals.delete(id);
    },
    // The queue stamps entries with Date.now(); a controllable clock
    // lets the pin cross the 60 s bound without real waiting.
    Date: { now: () => fakeNow },
    console,
  };
  runInNewContext(script, sandbox, { filename: "umami_queue.js" });

  return {
    click: (target) => {
      assert.ok(clickHandler, "queue script must install a click listener");
      clickHandler({ target });
    },
    tick: () => {
      // Snapshot: a flush clears its own interval mid-tick.
      for (const fn of [...intervals.values()]) fn();
    },
    advance: (ms) => {
      fakeNow += ms;
    },
    trackCalls,
    installTracker: () => {
      windowObj.umami = {
        track: (name: string) => {
          trackCalls.push(name);
        },
      };
    },
    intervalCount: () => intervals.size,
  };
}

test("click before tracker ready is queued and flushed exactly once on arrival", () => {
  const h = harness();
  h.click(umamiElement("hero_cta_download"));
  assert.deepEqual(h.trackCalls, [], "nothing sent before the tracker exists");
  assert.equal(h.intervalCount(), 1, "polling started");

  h.tick();
  assert.deepEqual(h.trackCalls, [], "still no tracker — no flush");

  h.installTracker();
  h.tick();
  assert.deepEqual(h.trackCalls, ["hero_cta_download"]);
  assert.equal(h.intervalCount(), 0, "polling stops after the flush");

  h.tick();
  assert.deepEqual(
    h.trackCalls,
    ["hero_cta_download"],
    "no duplicate flush on later ticks",
  );
});

test("click with the tracker already ready is left to the tracker (no dup)", () => {
  const h = harness();
  h.installTracker();
  h.click(umamiElement("open_webapp"));
  assert.equal(h.intervalCount(), 0, "queue polling must not start");
  h.tick();
  assert.deepEqual(h.trackCalls, [], "the queue itself never sends");
});

test("queue drops an entry past the per-entry 60s bound", () => {
  const h = harness();
  h.click(umamiElement("download_windows"));
  h.advance(61_000);
  h.tick();
  assert.equal(h.intervalCount(), 0, "polling stops once the queue is empty");
  h.installTracker();
  h.tick();
  assert.deepEqual(h.trackCalls, [], "dropped at the bound stays dropped");
});

test("a fresh entry survives while an older one expires (branch B)", () => {
  const h = harness();
  h.click(umamiElement("download_windows"));
  h.advance(50_000);
  h.click(umamiElement("download_linux"));
  h.advance(20_000);
  h.tick();
  h.installTracker();
  h.tick();
  assert.deepEqual(
    h.trackCalls,
    ["download_linux"],
    "only the entry past its own 60s bound drops",
  );
});

test("a click on a nested child queues the ancestor umami element event", () => {
  const h = harness();
  const anchor = umamiElement("open_webapp");
  // Real clicks land on the anchor's children (spans, badges); the queue
  // must resolve the event name through closest(), not event.target itself.
  const child: FakeElement = {
    closest: (selector) => (selector === "[data-umami-event]" ? anchor : null),
    getAttribute: () => null,
  };
  h.click(child);

  h.installTracker();
  h.tick();
  assert.deepEqual(h.trackCalls, ["open_webapp"]);
});

test("click on an element with an empty data-umami-event name is ignored", () => {
  const h = harness();
  const nameless: FakeElement = {
    closest: (selector) =>
      selector === "[data-umami-event]" ? nameless : null,
    getAttribute: (attr) => (attr === "data-umami-event" ? "" : null),
  };
  h.click(nameless);
  assert.equal(h.intervalCount(), 0, "no polling for a nameless click");
  h.installTracker();
  h.tick();
  assert.deepEqual(h.trackCalls, [], "nothing queued, nothing flushed");
});

test("clicks off umami elements are ignored", () => {
  const h = harness();
  h.click({ closest: () => null, getAttribute: () => null });
  assert.equal(h.intervalCount(), 0, "no polling for unrelated clicks");
});
