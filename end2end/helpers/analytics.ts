import { expect, test, type Page } from "@playwright/test";

import {
  notifyWaiters,
  SAMPLER_INIT,
  waitForEventImpl,
  type UmamiWaiter,
} from "./umami-wait.ts";

export {
  formatUmamiDiagnostics,
  pageDiagnostics,
  samplerDocId,
  UmamiWaitTimeoutError,
} from "./umami-wait.ts";
export type {
  UmamiPageDiagnostics,
  UmamiWaitOptions,
  UmamiWaitSnapshot,
} from "./umami-wait.ts";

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
  /** `platform` event property (uwuwu#3140). */
  platform?: string;
  /** `jlpt` event property; absent where the level is not known yet. */
  jlpt?: string;
  /** Node-side arrival stamp (ms since epoch) taken in the route handler. */
  arrivedAt: number;
}

/** One `identify` beacon captured from a `POST /api/send` (uwuwu#3140). */
export interface UmamiCapturedIdentify {
  /** Distinct id the tracker was given (the opaque account id). */
  id: string;
  /** Session data object sent alongside the id. */
  data: Record<string, unknown>;
  arrivedAt: number;
}

/** Read handle for events captured by {@link collectUmamiEvents}. */
export interface UmamiEventCollector {
  events: UmamiCapturedEvent[];
  /** Identify beacons in arrival order; kept apart from `events`. */
  identifies: UmamiCapturedIdentify[];
  /**
   * Event-driven wait (#2594 S0): resolves from the route handler the
   * moment the named beacon is intercepted — already-arrived events
   * resolve immediately. Rejects with {@link UmamiWaitTimeoutError};
   * with `forensicMs > 0` the observation window extends past the main
   * budget (outcome stays failure) to stamp late arrivals. The
   * implementation lives in `umami-wait.ts`.
   */
  waitForEvent(
    name: string,
    options: import("./umami-wait.ts").UmamiWaitOptions,
  ): Promise<UmamiCapturedEvent>;
  /** Flusher console warns (`Umami: …`) seen on the page so far. */
  flusherWarns: string[];
  /** Failed tracker-related requests (`script.js`, `/api/send`). */
  failedRequests: string[];
  /**
   * Distinct id of every beacon that carried one (identify, event,
   * pageview), in arrival order with the node-side arrival stamp
   * (uwuwu#3140: a logout must leave no later beacon on the old id).
   */
  identifiedBeacons: Array<{ id: string; arrivedAt: number }>;
  /**
   * Every intercepted beacon in arrival order with whether it carried
   * a Distinct ID (uwuwu#3140): the lower bound that proves an
   * anonymous beacon actually arrived after a logout — an empty leak
   * list alone proves nothing.
   */
  beaconArrivals: Array<{ identified: boolean; arrivedAt: number }>;
}

/**
 * Installs a page-level pass-through interception of the Umami collection
 * endpoint that records event payloads. Install BEFORE the walk starts
 * (routing applies to requests issued after the call); the tracker sends
 * via `sendBeacon`, so the body arrives with a text/plain content-type and
 * must be parsed from `postData()`.
 *
 * Callers wait event-driven via {@link UmamiEventCollector.waitForEvent}
 * — beacons land asynchronously after the triggering action. Alongside
 * the route, the collector installs the page sampler and the
 * console/requestfailed listeners whose state feeds
 * `pageDiagnostics` (all in `umami-wait.ts`).
 */
export async function collectUmamiEvents(
  page: Page,
): Promise<UmamiEventCollector> {
  const waiters = new Set<UmamiWaiter>();
  const collector: UmamiEventCollector = {
    events: [],
    identifies: [],
    flusherWarns: [],
    failedRequests: [],
    identifiedBeacons: [],
    beaconArrivals: [],
    waitForEvent(name, options) {
      return waitForEventImpl(collector.events, waiters, name, options);
    },
  };
  const record = (event: UmamiCapturedEvent): void => {
    collector.events.push(event);
    notifyWaiters(waiters, event);
  };
  page.on("console", (message) => {
    const text = message.text();
    // `includes`, not `startsWith`: tracing-wasm warns carry a level/
    // target prefix before the `Umami:` text, and those drops are
    // exactly the forensics this list exists for (uwuwu#2594).
    if (text.includes("Umami:")) collector.flusherWarns.push(text);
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
    recordBeacon(collector, route.request(), record);
    await route.continue();
  });
  return collector;
}

/** Files one intercepted beacon body into the collector lists. */
function recordBeacon(
  collector: UmamiEventCollector,
  request: { method(): string; postData(): string | null },
  record: (event: UmamiCapturedEvent) => void,
): void {
  if (request.method() !== "POST") return;
  const body = request.postData();
  if (!body) return;
  // Every intercepted beacon is an arrival, parseable or not:
  // `distinctIdOf` never throws and yields null for an unparseable body.
  const distinctId = distinctIdOf(body);
  collector.beaconArrivals.push({
    identified: distinctId !== null,
    arrivedAt: Date.now(),
  });
  try {
    const beacon = parseBeacon(body);
    if (distinctId !== null) {
      collector.identifiedBeacons.push({
        id: distinctId,
        arrivedAt: Date.now(),
      });
    }
    if (beacon?.identify) {
      collector.identifies.push({
        ...beacon.identify,
        arrivedAt: Date.now(),
      });
    } else if (beacon?.event) {
      record({ ...beacon.event, arrivedAt: Date.now() });
    }
  } catch {
    // Not the payload shape we track — pass it through.
  }
}

/**
 * Distinct id of any beacon body (the `payload.id` the tracker attaches
 * after `identify`), or `null` for an anonymous beacon.
 */
export function distinctIdOf(body: string): string | null {
  try {
    const { payload } = JSON.parse(body) as {
      payload?: Record<string, unknown>;
    };
    return typeof payload?.id === "string" ? payload.id : null;
  } catch {
    return null;
  }
}

/** A beacon body split into the one shape it carries, or `null`. */
function parseBeacon(body: string): ParsedBeacon | null {
  const parsed = JSON.parse(body) as {
    type?: string;
    payload?: Record<string, unknown>;
  };
  const payload = parsed.payload ?? {};
  if (parsed.type === "identify") {
    return typeof payload.id === "string"
      ? {
          identify: {
            id: payload.id,
            data: (payload.data ?? {}) as Record<string, unknown>,
          },
        }
      : null;
  }
  if (typeof payload.name !== "string") {
    return null;
  }
  const data = payload.data as Record<string, unknown> | undefined;
  return {
    event: {
      name: payload.name,
      locale: data?.locale as string | undefined,
      device: data?.device as string | undefined,
      platform: data?.platform as string | undefined,
      jlpt: data?.jlpt as string | undefined,
    },
  };
}

interface ParsedBeacon {
  identify?: Omit<UmamiCapturedIdentify, "arrivedAt">;
  event?: Omit<UmamiCapturedEvent, "arrivedAt">;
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
