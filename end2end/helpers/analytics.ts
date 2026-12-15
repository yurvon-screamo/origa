import { expect, test, type Page } from "@playwright/test";

/**
 * CI-build analytics guard (ADR-054).
 *
 * The dist served by e2e is compiled with `UMAMI_DISABLED=1`, so the Umami
 * tracker must not be present anywhere in the document. This guards the
 * build gate itself: if the CI env ever stops reaching the trunk build
 * (renamed variable, refactored step), CI data silently pollutes production
 * analytics — nothing else would fail.
 *
 * Skipped outside CI: local runs serve a regular trunk build where analytics
 * is enabled by default (mute locally by exporting `UMAMI_DISABLED=1` before
 * `npx playwright test` — the webServer inherits the environment).
 */
export async function expectUmamiTrackerAbsent(page: Page): Promise<void> {
  test.skip(
    !process.env.CI,
    "CI-build guard: dist outside CI keeps analytics enabled",
  );
  await expect(page.locator("script[data-website-id]")).toHaveCount(0);
}

/**
 * Skips the calling scenario when the Umami tracker is compiled out
 * (`UMAMI_DISABLED=1` — the CI dist, or a local run following the README's
 * mute recommendation). Unlike {@link expectUmamiTrackerAbsent} this is a
 * runtime probe, not a build-gate assertion: telemetry-delivery scenarios
 * need the real tracker, so a muted build is a legitimate skip, not a
 * failure.
 *
 * Exception: in CI the funnel scenario (telemetry.feature) runs on the
 * analytics dist from e2e-build-analytics, where the tracker is present —
 * a skip there means the wrong dist was served, so the ci.yml leg adds a
 * JSON anti-skip assert (passed + skipped=0) that turns this probe's skip
 * red. Locally the probe still serves muted runs (README).
 */
export async function skipWhenUmamiTrackerAbsent(page: Page): Promise<void> {
  const trackerPresent =
    (await page.locator("script[data-website-id]").count()) > 0;
  test.skip(
    !trackerPresent,
    "трекер Umami скомпилирован out (UMAMI_DISABLED=1) — сценарий требует сборки с включённой аналитикой",
  );
}

/** One Umami event captured from a `POST /api/send` beacon. */
export interface UmamiCapturedEvent {
  name: string;
  /** Event data property, when the tracker attached one. */
  locale?: string;
  device?: string;
  /** Node-side arrival stamp (ms since epoch) taken in the route handler. */
  arrivedAt: number;
}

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

/** Failure snapshot of {@link UmamiEventCollector.waitForEvent}. */
export interface UmamiWaitSnapshot {
  name: string;
  mainTimeoutMs: number;
  forensicMs: number;
  /** Arrival offset from wait start when the event landed in the forensic window, else null. */
  lateArrivalMs: number | null;
  /** Names of everything collected by reject time, in arrival order. */
  collected: string[];
}

/** Rejection of a {@link UmamiEventCollector.waitForEvent} wait. */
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

interface UmamiWaiter {
  name: string;
  settle: (event: UmamiCapturedEvent) => void;
  fail: (error: UmamiWaitTimeoutError) => void;
}

/** Read handle for events captured by {@link collectUmamiEvents}. */
export interface UmamiEventCollector {
  events: UmamiCapturedEvent[];
  /**
   * Event-driven wait (#2594 S0): resolves from the route handler the
   * moment the named beacon is intercepted — already-arrived events
   * resolve immediately. Rejects with {@link UmamiWaitTimeoutError};
   * with `forensicMs > 0` the observation window extends past the main
   * budget (outcome stays failure) to stamp late arrivals.
   */
  waitForEvent(
    name: string,
    options: UmamiWaitOptions,
  ): Promise<UmamiCapturedEvent>;
  /** Flusher console warns (`Umami: …`) seen on the page so far. */
  flusherWarns: string[];
  /** Failed tracker-related requests (`script.js`, `/api/send`). */
  failedRequests: string[];
}

/**
 * Installs a page-level pass-through interception of the Umami collection
 * endpoint that records event payloads. Install BEFORE the walk starts
 * (routing applies to requests issued after the call); the tracker sends
 * via `sendBeacon`, so the body arrives with a text/plain content-type and
 * must be parsed from `postData()`.
 *
 * Callers wait event-driven via {@link UmamiEventCollector.waitForEvent}
 * — beacons land asynchronously after the triggering action.
 */
/**
 * Page-side sampler installed via `addInitScript` (#2594 S0): stamps the
 * first moment `window.umami.track` becomes callable (`performance.now`
 * domain) and every click on a declarative `[data-umami-event]` element.
 * Runs on each navigation, so the reload in the telemetry Given is
 * covered; SPA transitions keep the same document and its stamps.
 */
const SAMPLER_INIT = (): void => {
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
      if (w.__umamiSampler) w.__umamiSampler.trackerReadyAt = performance.now();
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

export async function collectUmamiEvents(
  page: Page,
): Promise<UmamiEventCollector> {
  const waiters = new Set<UmamiWaiter>();
  const collector: UmamiEventCollector = {
    events: [],
    flusherWarns: [],
    failedRequests: [],
    waitForEvent(name, { timeoutMs, forensicMs = 0 }) {
      const arrived = collector.events.find((event) => event.name === name);
      if (arrived) return Promise.resolve(arrived);
      const startedAt = Date.now();
      return new Promise<UmamiCapturedEvent>((resolve, reject) => {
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
        const snapshot = (lateArrivalMs: number | null): UmamiWaitSnapshot => ({
          name,
          mainTimeoutMs: timeoutMs,
          forensicMs,
          lateArrivalMs,
          collected: collector.events.map((event) => event.name),
        });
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
                  snapshot(event.arrivedAt - startedAt),
                ),
              );
            }
          },
          fail(error) {
            if (settled) return;
            settled = true;
            cleanup();
            reject(error);
          },
        };
        waiters.add(waiter);
        timers.main = setTimeout(() => {
          if (forensicMs <= 0) {
            waiter.fail(new UmamiWaitTimeoutError(snapshot(null)));
            return;
          }
          timers.forensic = setTimeout(() => {
            waiter.fail(new UmamiWaitTimeoutError(snapshot(null)));
          }, forensicMs);
        }, timeoutMs);
      });
    },
  };
  const record = (event: UmamiCapturedEvent): void => {
    collector.events.push(event);
    for (const waiter of [...waiters]) {
      if (waiter.name === event.name) waiter.settle(event);
    }
  };
  page.on("console", (message) => {
    const text = message.text();
    if (text.startsWith("Umami:")) collector.flusherWarns.push(text);
  });
  page.on("requestfailed", (request) => {
    const url = request.url();
    if (url.includes("/script.js") || url.includes("/api/send")) {
      collector.failedRequests.push(
        `${url} :: ${request.failure()?.errorText ?? "failed"}`,
      );
    }
  });
  await page.addInitScript(SAMPLER_INIT);
  await page.route("**/api/send", async (route) => {
    const request = route.request();
    if (request.method() === "POST") {
      const body = request.postData();
      if (body) {
        try {
          const parsed = JSON.parse(body) as {
            payload?: { name?: string; data?: Record<string, unknown> };
          };
          if (parsed.payload?.name) {
            record({
              name: parsed.payload.name,
              locale: parsed.payload.data?.locale as string | undefined,
              device: parsed.payload.data?.device as string | undefined,
              arrivedAt: Date.now(),
            });
          }
        } catch {
          // Not the payload shape we track — pass it through.
        }
      }
    }
    await route.continue();
  });
  return collector;
}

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
    events: collector.events.map(({ name, arrivedAt }) => ({ name, arrivedAt })),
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

/**
 * Asserts `expected` appears in the collector as an ordered subsequence
 * (pageviews and unrelated events may interleave), checking the declared
 * event-data properties on each matched instance.
 */
export async function expectUmamiEventSequence(
  collector: UmamiEventCollector,
  expected: Array<{ name: string; locale?: string; device?: string }>,
): Promise<void> {
  const names = collector.events.map((event) => event.name);
  let cursor = 0;
  for (const expectedEvent of expected) {
    const offset = names.slice(cursor).indexOf(expectedEvent.name);
    expect(
      offset,
      `событие "${expectedEvent.name}" не найдено после позиции ${cursor} в [${names.join(", ")}]`,
    ).toBeGreaterThanOrEqual(0);
    cursor += offset + 1;
    const matched = collector.events[cursor - 1];
    if (expectedEvent.locale !== undefined) {
      expect(matched.locale, `locale у "${expectedEvent.name}"`).toBe(
        expectedEvent.locale,
      );
    }
    if (expectedEvent.device !== undefined) {
      expect(matched.device, `device у "${expectedEvent.name}"`).toBe(
        expectedEvent.device,
      );
    }
  }
}
