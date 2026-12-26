import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page } from "@playwright/test";

import {
  UmamiWaitTimeoutError,
  type UmamiEventCollector,
} from "./analytics.ts";
import {
  documentReplaced,
  enterOnboardingUnderCollector,
} from "./telemetry-entry.ts";

/**
 * Pins for the telemetry Given orchestration (uwuwu#2594 High 1): the
 * restart under the collector, the document-replacement proof and the
 * intro_start capture wait lived only in the step body, so deleting them
 * reddened nothing until the live leg. The fake Page EXECUTES whatever
 * function production hands to `evaluate` against stubbed globals (same
 * linkage discipline as the samplerDocId pin), and records call order.
 */

interface EntryPageState {
  /** Current sampler doc token of the stubbed document (getter — read lazily). */
  docId: () => string | null;
  /** Called when the goto lands — flips the token like a fresh document does. */
  onGoto?: () => void;
  trackerReadyAt?: number | null;
}

function entryPage(state: EntryPageState): {
  page: Page;
  calls: string[];
} {
  const calls: string[] = [];
  const page = {
    evaluate: async (fn: () => unknown) => {
      calls.push("evaluate");
      const g = globalThis as unknown as {
        window?: unknown;
        performance?: unknown;
      };
      const prevWindow = g.window;
      const prevPerformance = g.performance;
      try {
        g.window = {
          __umamiSampler: {
            trackerReadyAt: state.trackerReadyAt ?? null,
            get docId() {
              return state.docId();
            },
          },
          sessionStorage: {
            removeItem: () => {},
            getItem: () => null,
          },
        };
        g.performance = { getEntriesByType: () => [] };
        return fn();
      } finally {
        g.window = prevWindow;
        g.performance = prevPerformance;
      }
    },
    goto: async (url: string) => {
      // Settle asynchronously: the call is recorded when the navigation
      // resolves, so the order asserts pin that the helper AWAITS goto —
      // a fire-and-forget goto lets the wizard probe run first.
      await new Promise((resolve) => setTimeout(resolve, 5));
      state.onGoto?.();
      calls.push(`goto:${url}`);
    },
    getByTestId: () => ({ waitFor: async () => {} }),
  } as unknown as Page;
  return { page, calls };
}

function collectorWith(
  waitForEvent: UmamiEventCollector["waitForEvent"],
): UmamiEventCollector {
  return {
    events: [],
    identifies: [],
    flusherWarns: [],
    failedRequests: [],
    identifiedBeacons: [],
    beaconArrivals: [],
    waitForEvent,
  };
}

function deferred(): { promise: Promise<void>; resolve: () => void } {
  let resolve!: () => void;
  const promise = new Promise<void>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

test("enterOnboardingUnderCollector resolves only after the intro_start capture", async () => {
  const capture = deferred();
  let docId: string | null = null;
  const { page, calls } = entryPage({
    docId: () => docId,
    onGoto: () => {
      docId = "doc-entry";
    },
  });
  let waitName: string | null = null;
  let waitTimeoutMs: number | null = null;
  const waitEntered = deferred();
  const collector = collectorWith(async (name, options) => {
    calls.push(`wait:${name}`);
    waitName = name;
    waitTimeoutMs = options.timeoutMs;
    waitEntered.resolve();
    await capture.promise;
    return { name, arrivedAt: Date.now() };
  });

  let settled = false;
  const entry = enterOnboardingUnderCollector(page, collector, {
    isOnboardingShown: async () => {
      calls.push("wizard");
      return true;
    },
  }).then(() => {
    settled = true;
  });

  // Wait for the state, not a clock: the fake waitForEvent signals
  // its entry, so a loaded runner cannot outrun a fixed sleep window.
  await waitEntered.promise;
  // Yield one microtask tick: if the helper stopped awaiting the
  // capture (void waitForEvent), its promise has already resolved by
  // now and the .then above ran — the settled check below stays
  // honest instead of winning the race against that callback.
  await Promise.resolve();
  assert.equal(waitName, "onboarding_intro_start");
  assert.equal(
    waitTimeoutMs,
    60_000,
    "the capture wait runs at the contract budget",
  );
  assert.equal(
    settled,
    false,
    "the Given must not resolve before intro_start is captured",
  );
  const gotoAt = calls.indexOf("goto:/onboarding");
  const wizardAt = calls.indexOf("wizard");
  const waitAt = calls.indexOf("wait:onboarding_intro_start");
  assert.ok(
    gotoAt >= 0 && gotoAt < wizardAt && wizardAt < waitAt,
    "order: goto -> wizard mount -> capture wait",
  );

  capture.resolve();
  await entry;
  assert.equal(settled, true);
});

test("enterOnboardingUnderCollector rejects when the entry document does not replace the fixture document", async () => {
  const { page } = entryPage({ docId: () => null });
  let captureAttempts = 0;
  const collector = collectorWith(async (name) => {
    captureAttempts++;
    return { name, arrivedAt: Date.now() };
  });

  await assert.rejects(
    enterOnboardingUnderCollector(page, collector, {
      documentReplaceTimeoutMs: 60,
      documentPollMs: 10,
      isOnboardingShown: async () => true,
    }),
    (error: unknown) => {
      assert.ok(error instanceof Error);
      assert.match(error.message, /документ онбординга не заменён/);
      assert.match(error.message, /sampler docId до=null, после=null/);
      assert.match(error.message, /docId=null/);
      return true;
    },
  );
  assert.equal(
    captureAttempts,
    0,
    "the capture wait must not start without the document-replacement proof",
  );
});

test("enterOnboardingUnderCollector reports page diagnostics on a capture timeout", async () => {
  let docId: string | null = null;
  const { page } = entryPage({
    docId: () => docId,
    onGoto: () => {
      docId = "doc-entry";
    },
    trackerReadyAt: null,
  });
  const collector = collectorWith(async () => {
    throw new UmamiWaitTimeoutError({
      name: "onboarding_intro_start",
      mainTimeoutMs: 60_000,
      forensicMs: 0,
      lateArrivalMs: null,
      collected: [],
    });
  });

  await assert.rejects(
    enterOnboardingUnderCollector(page, collector, {
      isOnboardingShown: async () => true,
    }),
    (error: unknown) => {
      assert.ok(error instanceof Error);
      assert.match(error.message, /intro_start не перехвачен/);
      assert.match(error.message, /docId=doc-entry/);
      assert.match(error.message, /trackerReadyAt=never/);
      assert.match(error.message, /flusherWarns=/);
      return true;
    },
  );
});

test("enterOnboardingUnderCollector polls until the fresh token appears", async () => {
  let reads = 0;
  const { page, calls } = entryPage({
    docId: () => {
      reads++;
      return reads >= 3 ? "doc-entry" : null;
    },
  });
  // Probe #1 is the `before` read (fixture document: null), probe #2 the
  // first read after the entry goto (still null), probe #3 the first poll
  // tick — only then the fresh token appears.
  const collector = collectorWith(async (name) => {
    calls.push(`wait:${name}`);
    return { name, arrivedAt: Date.now() };
  });

  await enterOnboardingUnderCollector(page, collector, {
    isOnboardingShown: async () => true,
    documentReplaceTimeoutMs: 500,
    documentPollMs: 5,
  });

  assert.ok(
    reads >= 3,
    `the replacement proof must poll until the fresh token appears (reads=${reads})`,
  );
  assert.ok(
    calls.includes("wait:onboarding_intro_start"),
    "the capture wait starts once the token appeared",
  );
});

test("documentReplaced accepts a fresh token and rejects the same or absent token", () => {
  assert.equal(
    documentReplaced(null, "doc-entry"),
    true,
    "live flow: the fixture document has no sampler token (null)",
  );
  assert.equal(
    documentReplaced(null, null),
    false,
    "no token in the new document",
  );
  assert.equal(
    documentReplaced("doc-a", "doc-a"),
    false,
    "an unchanged token means the document was not replaced",
  );
  assert.equal(documentReplaced("doc-a", "doc-b"), true);
});
