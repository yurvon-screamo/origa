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
 * an already-ready tracker, and the 50x200ms give-up bound are pinned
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
  trackCalls: string[];
  installTracker: () => void;
  intervalCount: () => number;
}

function harness(): Harness {
  const trackCalls: string[] = [];
  const intervals = new Map<number, () => void>();
  let nextId = 1;
  let clickHandler: ((event: { target: FakeElement }) => void) | undefined;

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

test("queue gives up after the 50x200ms bound and drops the event", () => {
  const h = harness();
  h.click(umamiElement("download_windows"));
  for (let i = 0; i < 50; i++) h.tick();
  assert.equal(h.intervalCount(), 0, "polling stops at the bound");
  h.installTracker();
  h.tick();
  assert.deepEqual(h.trackCalls, [], "dropped at the bound stays dropped");
});

test("clicks off umami elements are ignored", () => {
  const h = harness();
  h.click({ closest: () => null, getAttribute: () => null });
  assert.equal(h.intervalCount(), 0, "no polling for unrelated clicks");
});
