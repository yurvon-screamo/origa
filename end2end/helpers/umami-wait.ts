import type { Page } from "@playwright/test";

import type { UmamiCapturedEvent, UmamiEventCollector } from "./analytics.ts";

/**
 * Event-driven wait, page sampler and failure diagnostics for the
 * Umami collector (split out of `analytics.ts`, uwuwu#2594 S0).
 * `analytics.ts` re-exports the public names from here so existing
 * imports (`telemetry.steps.ts`, `analytics.test.ts`) do not move.
 */

export interface UmamiWaitOptions {
  /** Main budget: waiting longer than this is the step's failure. */
  timeoutMs: number;
  /**
   * Forensic window (attribution series only, #2594 S1): after the main
   * budget expires, observation continues this long purely to stamp a
   * late arrival — the outcome stays a failure, the reject snapshot
   * carries `lateArrivalMs` (arrival offset from wait start) or `null`.
   */
  forensicMs?: number;
}

/** Failure snapshot of a collector wait. */
export interface UmamiWaitSnapshot {
  name: string;
  mainTimeoutMs: number;
  forensicMs: number;
  /** Arrival offset from wait start when the event landed in the forensic window, else null. */
  lateArrivalMs: number | null;
  /** Names of everything collected by reject time, in arrival order. */
  collected: string[];
}

/** Rejection of a collector wait that never landed in budget. */
export class UmamiWaitTimeoutError extends Error {
  readonly snapshot: UmamiWaitSnapshot;
  constructor(snapshot: UmamiWaitSnapshot) {
    super(
      `event "${snapshot.name}" not delivered within ${snapshot.mainTimeoutMs}ms` +
        (snapshot.lateArrivalMs !== null
          ? ` (arrived late at +${snapshot.lateArrivalMs}ms, forensic window)`
          : "") +
        `; collected=[${snapshot.collected.join(", ")}]`,
    );
    this.name = "UmamiWaitTimeoutError";
    this.snapshot = snapshot;
  }
}

/** One registered wait: settled synchronously by the route handler. */
export interface UmamiWaiter {
  name: string;
  settle: (event: UmamiCapturedEvent) => void;
  fail: (error: UmamiWaitTimeoutError) => void;
}

/** Delivers a freshly recorded event to every waiter on its name. */
export function notifyWaiters(
  waiters: Set<UmamiWaiter>,
  event: UmamiCapturedEvent,
): void {
  for (const waiter of [...waiters]) {
    if (waiter.name === event.name) waiter.settle(event);
  }
}

function buildSnapshot(
  events: UmamiCapturedEvent[],
  name: string,
  timeoutMs: number,
  forensicMs: number,
  lateArrivalMs: number | null,
): UmamiWaitSnapshot {
  return {
    name,
    mainTimeoutMs: timeoutMs,
    forensicMs,
    lateArrivalMs,
    collected: events.map((event) => event.name),
  };
}

interface ArmedWait {
  waiter: UmamiWaiter;
  arm: () => void;
}

interface ArmWaiterArgs {
  events: UmamiCapturedEvent[];
  waiters: Set<UmamiWaiter>;
  name: string;
  timeoutMs: number;
  forensicMs: number;
  startedAt: number;
  resolve: (event: UmamiCapturedEvent) => void;
  reject: (error: UmamiWaitTimeoutError) => void;
}

function armWaiter({
  events,
  waiters,
  name,
  timeoutMs,
  forensicMs,
  startedAt,
  resolve,
  reject,
}: ArmWaiterArgs): ArmedWait {
  let settled = false;
  const timers: {
    main?: ReturnType<typeof setTimeout>;
    forensic?: ReturnType<typeof setTimeout>;
  } = {};
  const cleanup = (): void => {
    if (timers.main) clearTimeout(timers.main);
    if (timers.forensic) clearTimeout(timers.forensic);
    waiters.delete(waiter);
  };
  const fail = (error: UmamiWaitTimeoutError): void => {
    if (settled) return;
    settled = true;
    cleanup();
    reject(error);
  };
  const waiter: UmamiWaiter = {
    name,
    settle(event) {
      if (settled) return;
      settled = true;
      cleanup();
      // Arriving before the main deadline resolves; arriving in
      // the forensic window still fails the step but stamps the
      // late offset for the attribution series.
      if (Date.now() - startedAt <= timeoutMs) {
        resolve(event);
      } else {
        reject(
          new UmamiWaitTimeoutError(
            buildSnapshot(
              events,
              name,
              timeoutMs,
              forensicMs,
              event.arrivedAt - startedAt,
            ),
          ),
        );
      }
    },
    fail,
  };
  const arm = (): void => {
    waiters.add(waiter);
    timers.main = setTimeout(() => {
      if (forensicMs <= 0) {
        fail(
          new UmamiWaitTimeoutError(
            buildSnapshot(events, name, timeoutMs, forensicMs, null),
          ),
        );
        return;
      }
      timers.forensic = setTimeout(() => {
        fail(
          new UmamiWaitTimeoutError(
            buildSnapshot(events, name, timeoutMs, forensicMs, null),
          ),
        );
      }, forensicMs);
    }, timeoutMs);
  };
  return { waiter, arm };
}

/**
 * The `waitForEvent` implementation behind the collector: resolves
 * immediately for an already-arrived event, otherwise from the route
 * handler via {@link notifyWaiters}. Settle is single-shot and every
 * timer is cleared on settle.
 */
export function waitForEventImpl(
  events: UmamiCapturedEvent[],
  waiters: Set<UmamiWaiter>,
  name: string,
  { timeoutMs, forensicMs = 0 }: UmamiWaitOptions,
): Promise<UmamiCapturedEvent> {
  const arrived = events.find((event) => event.name === name);
  if (arrived) return Promise.resolve(arrived);
  const startedAt = Date.now();
  return new Promise<UmamiCapturedEvent>((resolve, reject) => {
    armWaiter({
      events,
      waiters,
      name,
      timeoutMs,
      forensicMs,
      startedAt,
      resolve,
      reject,
    }).arm();
  });
}

/**
 * Page-side sampler installed via `addInitScript` (#2594 S0): stamps the
 * first moment `window.umami.track` becomes callable (`performance.now`
 * domain) and every click on a declarative `[data-umami-event]` element.
 * Runs on each navigation, so the reload in the telemetry Given is
 * covered; SPA transitions keep the same document and its stamps.
 */
export const SAMPLER_INIT = (): void => {
  const w = window as unknown as {
    __umamiSampler?: {
      trackerReadyAt: number | null;
      clicks: Array<{ name: string; at: number }>;
    };
    umami?: { track?: unknown };
  };
  w.__umamiSampler = { trackerReadyAt: null, clicks: [] };
  const record = (): void => {
    if (w.__umamiSampler?.trackerReadyAt !== null) return;
    if (w.umami && typeof w.umami.track === "function") {
      if (w.__umamiSampler) {
        w.__umamiSampler.trackerReadyAt = performance.now();
      }
    }
  };
  record();
  const iv = window.setInterval(() => {
    record();
    if (w.__umamiSampler?.trackerReadyAt !== null) {
      window.clearInterval(iv);
    }
  }, 50);
  document.addEventListener(
    "click",
    (event) => {
      const target = event.target as Element | null;
      const el = target?.closest?.("[data-umami-event]");
      if (el && w.__umamiSampler) {
        w.__umamiSampler.clicks.push({
          name: el.getAttribute("data-umami-event") ?? "",
          at: performance.now(),
        });
      }
    },
    true,
  );
};

/** Page-side diagnostics merged by {@link pageDiagnostics}. */
export interface UmamiPageDiagnostics {
  events: Array<{ name: string; arrivedAt: number }>;
  /** `performance.now` domain (page clock), null when the tracker never became ready on this document. */
  trackerReadyAt: number | null;
  declarativeClicks: Array<{ name: string; at: number }>;
  /** trackerReadyAt − last click of `eventName`, page clock; null when either side is missing. */
  trackerReadyMinusClickMs: number | null;
  flusherWarns: string[];
  failedRequests: string[];
  navigations: string;
}

/**
 * Failure forensics for a telemetry wait (#2594 S0): collected events with
 * arrival stamps, sampler state (tracker readiness vs the declarative
 * finish click, same page clock), flusher warns, failed tracker
 * requests and navigation entries. Every page read is guarded — an
 * unavailable page yields nulls instead of masking the wait failure.
 */
export async function pageDiagnostics(
  page: Page,
  collector: UmamiEventCollector,
  eventName: string,
): Promise<UmamiPageDiagnostics> {
  let trackerReadyAt: number | null = null;
  let declarativeClicks: UmamiPageDiagnostics["declarativeClicks"] = [];
  let navigations = "";
  try {
    const sampled = await page.evaluate(() => {
      const w = window as unknown as {
        __umamiSampler?: {
          trackerReadyAt: number | null;
          clicks: Array<{ name: string; at: number }>;
        };
      };
      return {
        trackerReadyAt: w.__umamiSampler?.trackerReadyAt ?? null,
        clicks: w.__umamiSampler?.clicks ?? [],
        navigations: performance
          .getEntriesByType("navigation")
          .map(
            (entry) =>
              `${(entry as PerformanceNavigationTiming).type}:${new URL(entry.name).pathname}`,
          )
          .join(","),
      };
    });
    trackerReadyAt = sampled.trackerReadyAt;
    declarativeClicks = sampled.clicks;
    navigations = sampled.navigations;
  } catch {
    // Page gone (closed/crashed) — diagnostics degrade to node-side state.
  }
  const click = [...declarativeClicks]
    .reverse()
    .find((entry) => entry.name === eventName);
  return {
    events: collector.events.map(({ name, arrivedAt }) => ({
      name,
      arrivedAt,
    })),
    trackerReadyAt,
    declarativeClicks,
    trackerReadyMinusClickMs:
      trackerReadyAt !== null && click
        ? Math.round(trackerReadyAt - click.at)
        : null,
    flusherWarns: [...collector.flusherWarns],
    failedRequests: [...collector.failedRequests],
    navigations,
  };
}

/** One-line rendering of {@link UmamiPageDiagnostics} for assert messages. */
export function formatUmamiDiagnostics(
  diagnostics: UmamiPageDiagnostics,
): string {
  const events = diagnostics.events
    .map((event) => `${event.name}@${event.arrivedAt}`)
    .join(" ");
  const clicks = diagnostics.declarativeClicks
    .map((click) => `${click.name}@${Math.round(click.at)}`)
    .join(" ");
  return [
    `events=[${events}]`,
    `trackerReadyAt=${diagnostics.trackerReadyAt === null ? "never" : Math.round(diagnostics.trackerReadyAt)}`,
    `trackerReadyMinusFinishClickMs=${diagnostics.trackerReadyMinusClickMs ?? "n/a"}`,
    `declarativeClicks=[${clicks}]`,
    `flusherWarns=[${diagnostics.flusherWarns.join(" | ")}]`,
    `failedRequests=[${diagnostics.failedRequests.join(" | ")}]`,
    `navigations=[${diagnostics.navigations}]`,
  ].join("; ");
}
