/**
 * Waiting primitives that express a STATE, not a duration.
 *
 * Decision tree for every wait in the suite:
 *
 *   1) The expected state is observable (a DOM node, a value in the local
 *      store) → `expect.poll` / `expect(...)`: Playwright retries until the
 *      state appears, no sleep involved.
 *   2) A counter has to SETTLE (a request stream, a rendered progress) →
 *      `waitUntilStable`: the wait ends when the counter stops changing.
 *   3) Nothing marks the end (network silence) → `waitUntilStable` with an
 *      explicit quiet window.
 *
 * A blind `waitForTimeout` is only allowed for an intentional animation
 * pause — and then it carries a comment saying why.
 */

import type { Locator, Page } from "@playwright/test";

const DEFAULT_VISIBLE_TIMEOUT_MS = 60_000;
const DEFAULT_RETRY_TIMEOUT_MS = 90_000;

/** Options of {@link waitForVisible} / {@link waitForColdBoot}. */
export interface VisibleWaitOptions {
  /** Screen marker named in the error when the ceiling is hit. */
  label: string;
  /** Hang guard, not a delay: the wait ends as soon as the state is there. */
  timeoutMs?: number;
  /** Budget of the second attempt in {@link waitForColdBoot}. */
  retryTimeoutMs?: number;
}

/**
 * Waits until a locator is visible. No sleep: Playwright polls the DOM and
 * returns on the first frame where the marker is present.
 */
export async function waitForVisible(
  ready: Locator,
  options: VisibleWaitOptions,
): Promise<void> {
  const timeoutMs = options.timeoutMs ?? DEFAULT_VISIBLE_TIMEOUT_MS;
  try {
    await ready.waitFor({ state: "visible", timeout: timeoutMs });
  } catch (error) {
    throw new Error(
      `waitForVisible(${options.label}): marker still hidden after ${timeoutMs} ms`,
      { cause: error },
    );
  }
}

/**
 * Brings a protected screen up through the session-migration cold-boot race.
 *
 * A cold load can render the login screen while the stored session is still
 * being migrated. The marker wait ends on the screen itself; only when that
 * fails do we look at an observable sign — a stored session with no screen —
 * and reload once. Without a stored session the failure is a login problem,
 * not a cold boot, so it is rethrown instead of being hidden by a retry.
 *
 * Both timeouts are ceilings against a hung app. Nothing here sleeps for a
 * guessed number of milliseconds.
 */
export async function waitForColdBoot(
  page: Page,
  ready: Locator,
  options: VisibleWaitOptions,
): Promise<void> {
  try {
    await waitForVisible(ready, options);
    return;
  } catch (firstError) {
    const session = await page.evaluate(() =>
      Boolean(localStorage.getItem("trailbase_session")),
    );
    if (!session) {
      throw new Error(
        `waitForColdBoot(${options.label}): no stored session after ` +
          `${options.timeoutMs ?? DEFAULT_VISIBLE_TIMEOUT_MS} ms — not a ` +
          `session-migration race; refusing a blind reload`,
        { cause: firstError },
      );
    }
  }

  await page.reload({ waitUntil: "domcontentloaded" });
  await waitForVisible(ready, {
    ...options,
    timeoutMs: options.retryTimeoutMs ?? DEFAULT_RETRY_TIMEOUT_MS,
  });
}

/**
 * Waits for the browser's font set to finish loading. A fixed "fonts settle"
 * sleep either wastes time on a fast machine or shoots before the webfonts
 * land on a slow one; `document.fonts.ready` marks the state directly.
 */
export async function waitForFontsReady(page: Page): Promise<void> {
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** Options of {@link waitUntilStable}. */
export interface StableWaitOptions {
  /** Name of the observed counter — it appears in the error message. */
  label: string;
  /** How long the counter must stay unchanged to count as settled. */
  quietMs: number;
  /** Upper bound of the whole wait. */
  timeoutMs: number;
  /** Sampling interval (default 250 ms). */
  pollMs?: number;
}

const DEFAULT_POLL_MS = 250;

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * Waits until the observed counter stops changing for `quietMs`.
 *
 * Use it when the end of an operation is not marked by a single state but
 * by the absence of further changes: a chunk stream that stopped asking
 * for data, a request log that went quiet, a rendered list that settled.
 *
 * The wait fails loudly with the last observed value — a silent fallback
 * would move the failure into a later, less readable assertion.
 */
export async function waitUntilStable(
  read: () => number | Promise<number>,
  options: StableWaitOptions,
): Promise<void> {
  const pollMs = options.pollMs ?? DEFAULT_POLL_MS;
  const deadline = Date.now() + options.timeoutMs;
  let last = await read();
  let lastChangeAt = Date.now();

  while (Date.now() < deadline) {
    await sleep(pollMs);
    const current = await read();
    if (current !== last) {
      last = current;
      lastChangeAt = Date.now();
      continue;
    }
    if (Date.now() - lastChangeAt >= options.quietMs) {
      return;
    }
  }

  throw new Error(
    `waitUntilStable(${options.label}): the counter did not settle within ` +
      `${options.timeoutMs} ms — last value ${last}, required quiet window ` +
      `${options.quietMs} ms`,
  );
}
