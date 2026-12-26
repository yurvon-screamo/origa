import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page, Route } from "@playwright/test";

import {
  collectUmamiEvents,
  distinctIdOf,
  formatUmamiDiagnostics,
  pageDiagnostics,
  samplerDocId,
  UmamiWaitTimeoutError,
  type UmamiEventCollector,
} from "./analytics.ts";
import {
  readSamplerDocId,
  SAMPLER_INIT,
  samplePageState,
} from "./umami-wait.ts";

/**
 * Pins for the event-driven waiter of task #2594 S0: the route handler
 * settles the wait (no polling), an already-arrived event resolves
 * immediately, and a forensic window stamps a late arrival while the
 * outcome stays a failure. The fake Page records the installed handlers
 * so the test drives the exact callbacks production code registered.
 */
interface FakePage {
  page: Page;
  deliver: (name: string) => Promise<void>;
  deliverRaw: (body: string) => Promise<void>;
  initScripts: unknown[];
  emit: (event: string, payload: unknown) => void;
}

function fakePage(): FakePage {
  let routeHandler: ((route: Route) => Promise<void>) | undefined;
  const initScripts: unknown[] = [];
  const listeners = new Map<string, Array<(payload: unknown) => void>>();
  const page = {
    route: async (
      _pattern: string,
      handler: (route: Route) => Promise<void>,
    ) => {
      routeHandler = handler;
    },
    addInitScript: async (fn: unknown) => {
      initScripts.push(fn);
    },
    on: async (event: string, handler: (payload: unknown) => void) => {
      const registered = listeners.get(event) ?? [];
      registered.push(handler);
      listeners.set(event, registered);
    },
  } as unknown as Page;
  const deliverRaw = async (body: string): Promise<void> => {
    assert.ok(routeHandler, "route handler must be installed");
    const route = {
      request: () => ({ method: () => "POST", postData: () => body }),
      continue: async () => {},
    } as unknown as Route;
    await routeHandler(route);
  };
  const deliver = async (name: string): Promise<void> => {
    await deliverRaw(JSON.stringify({ payload: { name, data: {} } }));
  };
  const emit = (event: string, payload: unknown): void => {
    for (const handler of listeners.get(event) ?? []) handler(payload);
  };
  return { page, deliver, deliverRaw, initScripts, emit };
}

const delay = (ms: number): Promise<void> =>
  new Promise((resolve) => setTimeout(resolve, ms));

test("waitForEvent resolves from the route handler when the beacon lands", async () => {
  const { page, deliver, initScripts } = fakePage();
  const collector: UmamiEventCollector = await collectUmamiEvents(page);
  assert.equal(initScripts.length, 1, "sampler init script installed");
  const wait = collector.waitForEvent("onboarding_complete", {
    timeoutMs: 5_000,
  });
  await deliver("onboarding_intro_start");
  await deliver("onboarding_complete");
  const event = await wait;
  assert.equal(event.name, "onboarding_complete");
  assert.equal(typeof event.arrivedAt, "number");
});

test("waitForEvent resolves immediately when the event already arrived", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  await deliver("onboarding_complete");
  const event = await collector.waitForEvent("onboarding_complete", {
    timeoutMs: 5_000,
  });
  assert.equal(event.name, "onboarding_complete");
});

test("forensic window rejects with a late-arrival stamp and collected names", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  await deliver("onboarding_intro_start");
  const wait = collector.waitForEvent("onboarding_complete", {
    timeoutMs: 30,
    forensicMs: 2_000,
  });
  await delay(60);
  await deliver("onboarding_complete");
  await assert.rejects(wait, (error: unknown) => {
    assert.ok(error instanceof UmamiWaitTimeoutError);
    assert.ok(
      (error.snapshot.lateArrivalMs ?? 0) > 30,
      `late stamp past the main budget, got ${error.snapshot.lateArrivalMs}`,
    );
    assert.deepEqual(error.snapshot.collected, [
      "onboarding_intro_start",
      "onboarding_complete",
    ]);
    return true;
  });
});

test("forensic expiry rejects with lateArrivalMs null while a late beacon still lands in the collector", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  const wait = collector.waitForEvent("onboarding_complete", {
    timeoutMs: 20,
    forensicMs: 40,
  });
  await assert.rejects(wait, (error: unknown) => {
    assert.ok(error instanceof UmamiWaitTimeoutError);
    assert.equal(error.snapshot.lateArrivalMs, null);
    assert.deepEqual(error.snapshot.collected, []);
    return true;
  });
  // A beacon arriving after the reject still lands in the collector; the
  // rejected wait is not resurrected (its Promise is already settled).
  await deliver("onboarding_complete");
  await delay(10);
  assert.equal(collector.events.length, 1);
});

test("waitForEvent settles only on its own event name, not on other beacons", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  let settled = false;
  const wait = collector
    .waitForEvent("onboarding_complete", { timeoutMs: 5_000 })
    .then((event) => {
      settled = true;
      return event;
    });

  await deliver("onboarding_intro_start");
  await delay(20);
  assert.equal(settled, false, "an unrelated beacon must not settle the wait");

  await deliver("onboarding_complete");
  const event = await wait;
  assert.equal(settled, true);
  assert.equal(event.name, "onboarding_complete");
});

test("timeout snapshot lists the events that did arrive before the deadline", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  const wait = collector.waitForEvent("onboarding_complete", {
    timeoutMs: 30,
  });
  await deliver("onboarding_intro_start");
  await deliver("onboarding_scoring_start");
  await assert.rejects(wait, (error: unknown) => {
    assert.ok(error instanceof UmamiWaitTimeoutError);
    assert.equal(error.snapshot.lateArrivalMs, null);
    assert.deepEqual(error.snapshot.collected, [
      "onboarding_intro_start",
      "onboarding_scoring_start",
    ]);
    return true;
  });
});

function pageWithSampler(
  sampled:
    | {
        trackerReadyAt: number | null;
        docId?: string | null;
        lastStartStep?: string | null;
        navigations: string;
      }
    | Error,
  seen?: unknown[],
): Page {
  return {
    evaluate: async (fn: () => unknown) => {
      if (seen) seen.push(fn);
      if (sampled instanceof Error) throw sampled;
      // Execute whatever function production hands to evaluate against
      // stubbed page globals — a stub constant in place of the real body
      // fails the value asserts (linkage pin, same as samplerDocId).
      const g = globalThis as unknown as {
        window?: unknown;
        performance?: unknown;
      };
      const prevWindow = g.window;
      const prevPerformance = g.performance;
      try {
        g.window = {
          __umamiSampler: {
            trackerReadyAt: sampled.trackerReadyAt,
            docId: sampled.docId ?? null,
          },
          sessionStorage: { getItem: () => sampled.lastStartStep ?? null },
        };
        g.performance = {
          getEntriesByType: () =>
            sampled.navigations
              .split(",")
              .filter((entry) => entry.length > 0)
              .map((entry) => {
                const [type, ...path] = entry.split(":");
                return { type, name: `http://localhost:2347${path.join(":")}` };
              }),
        };
        return fn();
      } finally {
        g.window = prevWindow;
        g.performance = prevPerformance;
      }
    },
  } as unknown as Page;
}

test("pageDiagnostics evaluates the production samplePageState body", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  await deliver("onboarding_intro_start");
  const seen: unknown[] = [];
  await pageDiagnostics(
    pageWithSampler(
      {
        trackerReadyAt: 42,
        docId: "doc-1",
        lastStartStep: "intro",
        navigations: "navigate:/onboarding",
      },
      seen,
    ),
    collector,
  );
  assert.deepEqual(seen, [samplePageState]);
});

test("pageDiagnostics merges sampler state with collector state", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  await deliver("onboarding_intro_start");
  collector.flusherWarns.push("Umami: dropped 1 queued event(s)");
  collector.failedRequests.push("https://x/script.js :: net::ERR_FAILED");

  const diagnostics = await pageDiagnostics(
    pageWithSampler({
      trackerReadyAt: 1234.6,
      docId: "doc-1",
      lastStartStep: "intro",
      navigations: "reload:/onboarding",
    }),
    collector,
  );

  assert.equal(diagnostics.trackerReadyAt, 1234.6);
  assert.equal(diagnostics.docId, "doc-1");
  assert.equal(diagnostics.lastStartStep, "intro");
  assert.equal(diagnostics.navigations, "reload:/onboarding");
  assert.deepEqual(
    diagnostics.events.map((event) => event.name),
    ["onboarding_intro_start"],
  );
  assert.equal(typeof diagnostics.events[0].arrivedAt, "number");
  assert.deepEqual(diagnostics.flusherWarns, [
    "Umami: dropped 1 queued event(s)",
  ]);
  assert.deepEqual(diagnostics.failedRequests, [
    "https://x/script.js :: net::ERR_FAILED",
  ]);
});

test("pageDiagnostics degrades to node-side state when the page is gone", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  await deliver("onboarding_intro_start");

  // A closed/crashed page must not mask the wait failure being diagnosed.
  const diagnostics = await pageDiagnostics(
    pageWithSampler(new Error("Target closed")),
    collector,
  );

  assert.equal(diagnostics.trackerReadyAt, null);
  assert.equal(diagnostics.docId, null);
  assert.equal(diagnostics.lastStartStep, null);
  assert.equal(diagnostics.navigations, "");
  assert.deepEqual(
    diagnostics.events.map((event) => event.name),
    ["onboarding_intro_start"],
  );
});

test("formatUmamiDiagnostics renders stamps, warns and the never-ready marker", async () => {
  const rendered = formatUmamiDiagnostics({
    events: [{ name: "onboarding_complete", arrivedAt: 1_700_000_000_123 }],
    docId: "doc-1",
    trackerReadyAt: null,
    lastStartStep: "intro",
    flusherWarns: ["Umami: dropped 2 queued event(s)"],
    failedRequests: [],
    navigations: "reload:/onboarding",
  });
  assert.ok(rendered.includes("onboarding_complete@1700000000123"), rendered);
  assert.ok(rendered.includes("trackerReadyAt=never"), rendered);
  assert.ok(rendered.includes("Umami: dropped 2 queued event(s)"), rendered);
  assert.ok(rendered.includes("reload:/onboarding"), rendered);
  assert.ok(rendered.includes("docId=doc-1"), rendered);
  assert.ok(rendered.includes("dedupLastStart=intro"), rendered);

  const ready = formatUmamiDiagnostics({
    events: [],
    docId: null,
    trackerReadyAt: 1234.6,
    lastStartStep: null,
    flusherWarns: [],
    failedRequests: [],
    navigations: "",
  });
  assert.ok(ready.includes("trackerReadyAt=1235"), ready);
  assert.ok(ready.includes("docId=null"), ready);
  assert.ok(ready.includes("dedupLastStart=null"), ready);
});

test("samplePageState reads doc token, readiness and dedup key from the page globals", () => {
  interface FakeGlobals {
    window?: unknown;
    performance?: unknown;
  }
  const g = globalThis as FakeGlobals;
  const prevWindow = g.window;
  const prevPerformance = g.performance;
  g.performance = {
    getEntriesByType: () => [
      { type: "navigate", name: "http://localhost:2347/onboarding" },
    ],
  };
  try {
    g.window = {
      __umamiSampler: { trackerReadyAt: 42.5, docId: "doc-1" },
      sessionStorage: { getItem: () => "intro" },
    };
    const sampled = samplePageState();
    assert.equal(sampled.docId, "doc-1");
    assert.equal(sampled.trackerReadyAt, 42.5);
    assert.equal(sampled.lastStartStep, "intro");
    assert.equal(sampled.navigations, "navigate:/onboarding");

    // Storage unreadable must not masquerade as "key absent" (null).
    g.window = {
      __umamiSampler: { trackerReadyAt: null },
      sessionStorage: {
        getItem: () => {
          throw new Error("denied");
        },
      },
    };
    const denied = samplePageState();
    assert.equal(denied.lastStartStep, "<unavailable>");
    assert.equal(denied.docId, null);
  } finally {
    g.window = prevWindow;
    g.performance = prevPerformance;
  }
});

test("collectUmamiEvents captures Umami warns behind a tracing prefix", async () => {
  const { page, emit } = fakePage();
  const collector = await collectUmamiEvents(page);

  // tracing-wasm prefixes its console records with level/target: the
  // collector must match the Umami text anywhere in the line, not only at
  // the start (uwuwu#2594 round 1 fix).
  emit("console", {
    text: () =>
      "WARN origa_ui: Umami: window.umami.track missing, dropped event onboarding_intro_start",
  });
  emit("console", { text: () => "INFO: unrelated page log" });

  assert.deepEqual(collector.flusherWarns, [
    "WARN origa_ui: Umami: window.umami.track missing, dropped event onboarding_intro_start",
  ]);
});

test("collectUmamiEvents records failed tracker requests and ignores unrelated ones", async () => {
  const { page, emit } = fakePage();
  const collector = await collectUmamiEvents(page);

  emit("requestfailed", {
    url: () => "https://umami.origa.uwuwu.net/script.js",
    failure: () => ({ errorText: "net::ERR_ABORTED" }),
  });
  emit("requestfailed", {
    url: () => "http://localhost:1420/public/logo-32.png",
    failure: () => ({ errorText: "net::ERR_FAILED" }),
  });

  assert.deepEqual(collector.failedRequests, [
    "https://umami.origa.uwuwu.net/script.js :: net::ERR_ABORTED",
  ]);
});

test("samplerDocId reads the document token and degrades to null", async () => {
  const sampled = {
    evaluate: async () => "doc-1",
  } as unknown as Page;
  assert.equal(await samplerDocId(sampled), "doc-1");

  const noSampler = {
    evaluate: async () => null,
  } as unknown as Page;
  assert.equal(await samplerDocId(noSampler), null);

  const gone = {
    evaluate: async () => {
      throw new Error("Target closed");
    },
  } as unknown as Page;
  assert.equal(await samplerDocId(gone), null);
});

test("samplerDocId passes the production readSamplerDocId body to evaluate", async () => {
  // The linkage pin reviewers noted as held only by the live scenario:
  // the fake page EXECUTES whatever function samplerDocId hands to
  // evaluate, against a stubbed page global — a stub constant in place
  // of the real body fails both the identity and the value asserts.
  interface FakeGlobals {
    window?: unknown;
  }
  const g = globalThis as FakeGlobals;
  const prevWindow = g.window;
  let passedFn: unknown = null;
  const page = {
    evaluate: async (fn: () => string | null) => {
      passedFn = fn;
      return fn();
    },
  } as unknown as Page;
  try {
    g.window = { __umamiSampler: { docId: "doc-link" } };
    assert.equal(await samplerDocId(page), "doc-link");
    assert.equal(passedFn, readSamplerDocId);
  } finally {
    g.window = prevWindow;
  }
});

test("SAMPLER_INIT gives each document a fresh token and stamps readiness", () => {
  const g = globalThis as unknown as { window?: unknown };
  const prevWindow = g.window;
  const prevRandom = Math.random;
  const randomValues = [0.1, 0.7];
  let randomCall = 0;
  Math.random = () => randomValues[randomCall++] ?? 0.5;
  try {
    interface Sampler {
      trackerReadyAt: number | null;
      docId: string;
    }
    const install = () => {
      const intervals: Array<{ id: number; fn: () => void }> = [];
      const cleared: number[] = [];
      let nextId = 1;
      const windowObj: Record<string, unknown> = {
        setInterval: (fn: () => void) => {
          const id = nextId++;
          intervals.push({ id, fn });
          return id;
        },
        clearInterval: (id: number) => {
          cleared.push(id);
        },
      };
      g.window = windowObj;
      SAMPLER_INIT();
      const sampler = windowObj.__umamiSampler as Sampler;
      return { windowObj, sampler, intervals, cleared };
    };

    const first = install();
    assert.equal(first.sampler.trackerReadyAt, null, "no tracker yet");
    assert.ok(first.sampler.docId.length > 0, "a token is minted");

    // The tracker appears: the next poll samples readiness on the page clock
    // and stops polling.
    first.windowObj.umami = { track: () => {} };
    first.intervals[0].fn();
    assert.equal(typeof first.sampler.trackerReadyAt, "number");
    assert.ok(
      (first.sampler.trackerReadyAt ?? 0) > 0,
      "readiness is stamped with performance.now()",
    );
    assert.deepEqual(first.cleared, [first.intervals[0].id]);

    // A new document (next navigation) gets a different token.
    const second = install();
    assert.notEqual(second.sampler.docId, first.sampler.docId);
  } finally {
    g.window = prevWindow;
    Math.random = prevRandom;
  }
});

test("readSamplerDocId returns the token and null without a sampler", () => {
  interface FakeGlobals {
    window?: unknown;
  }
  const g = globalThis as FakeGlobals;
  const prevWindow = g.window;
  try {
    g.window = { __umamiSampler: { docId: "doc-9" } };
    assert.equal(readSamplerDocId(), "doc-9");
    // No sampler in this document (predates the collector): null, not
    // a sentinel string — the Given compares identity against it.
    g.window = {};
    assert.equal(readSamplerDocId(), null);
  } finally {
    g.window = prevWindow;
  }
});

// uwuwu#3140: identify beacons and the new event properties.

test("collectUmamiEvents files an identify beacon apart from events", async () => {
  const { page, deliverRaw } = fakePage();
  const collector = await collectUmamiEvents(page);

  await deliverRaw(
    JSON.stringify({
      type: "identify",
      payload: {
        website: "w",
        id: "01ABCDEFGHJKLMNOPQRSTUVWX",
        data: { locale: "ru", jlpt: "N5", platform: "web" },
      },
    }),
  );
  await deliverRaw(
    JSON.stringify({ payload: { name: "lesson_finish", data: {} } }),
  );

  assert.deepEqual(
    collector.identifies.map((identify) => identify.id),
    ["01ABCDEFGHJKLMNOPQRSTUVWX"],
  );
  assert.deepEqual(collector.identifies[0].data, {
    locale: "ru",
    jlpt: "N5",
    platform: "web",
  });
  assert.deepEqual(
    collector.events.map((event) => event.name),
    ["lesson_finish"],
  );
});

test("collectUmamiEvents captures platform and jlpt of an event", async () => {
  const { page, deliverRaw } = fakePage();
  const collector = await collectUmamiEvents(page);

  await deliverRaw(
    JSON.stringify({
      payload: {
        name: "onboarding_jlpt_complete",
        data: { locale: "ru", device: "desktop", platform: "web", jlpt: "N4" },
      },
    }),
  );
  await deliverRaw(
    JSON.stringify({
      payload: { name: "onboarding_intro_start", data: { platform: "web" } },
    }),
  );

  const [withLevel, withoutLevel] = collector.events;
  assert.equal(withLevel.platform, "web");
  assert.equal(withLevel.jlpt, "N4");
  assert.equal(withLevel.device, "desktop");
  assert.equal(withoutLevel.platform, "web");
  assert.equal(withoutLevel.jlpt, undefined);
});

test("collectUmamiEvents lists the distinct id of every identified beacon", async () => {
  const { page, deliverRaw } = fakePage();
  const collector = await collectUmamiEvents(page);

  // An identify, a pageview and an event on the same id, then an
  // anonymous pageview after a logout.
  const id = "01ABCDEFGHJKLMNOPQRSTUVWX";
  for (const body of [
    { type: "identify", payload: { id, data: {} } },
    { payload: { url: "/profile", id } },
    { payload: { name: "lesson_finish", data: {}, id } },
    { payload: { url: "/login" } },
  ]) {
    await deliverRaw(JSON.stringify(body));
  }
  await deliverRaw("not json");

  assert.deepEqual(
    collector.identifiedBeacons.map(({ id }) => id),
    [
      "01ABCDEFGHJKLMNOPQRSTUVWX",
      "01ABCDEFGHJKLMNOPQRSTUVWX",
      "01ABCDEFGHJKLMNOPQRSTUVWX",
    ],
  );
  assert.equal(distinctIdOf(JSON.stringify({ payload: { id: 7 } })), null);
  // Every beacon is an arrival; only the anonymous ones (the post-logout
  // pageview and the unparseable body) carry no Distinct ID.
  assert.deepEqual(
    collector.beaconArrivals.map(({ identified }) => identified),
    [true, true, true, false, false],
  );
});
