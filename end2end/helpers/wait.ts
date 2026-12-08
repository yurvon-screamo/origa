/**
 * Waiting primitives that express a STATE, not a duration.
 *
 * Decision tree for every wait in the suite:
 *
 *   1) The expected state is observable (a DOM node, a value in the local
 *      store) → `expect.poll` / `expect(...)`: Playwright retries until the
 *      state appears, no sleep involved. A protected screen on a cold boot
 *      goes through `waitForColdBoot` below — do not write a private
 *      catch/reload in a scenario; an app ready to shoot also awaits
 *      `waitForFontsReady`.
 *   2) A counter has to SETTLE (a request stream, a rendered progress) →
 *      `waitUntilStable`: the wait ends when the counter stops changing.
 *   3) Nothing marks the end (network silence) → `waitUntilStable` with an
 *      explicit quiet window.
 *
 * A blind `waitForTimeout` is only allowed for an intentional animation
 * pause — and then it carries a comment saying why.
 */

import type { Locator, Page } from "@playwright/test";

import { hasStoredSession } from "./login-completion.ts";

const DEFAULT_VISIBLE_TIMEOUT_MS = 60_000;
const DEFAULT_RETRY_TIMEOUT_MS = 90_000;
const DEFAULT_FONTS_TIMEOUT_MS = 30_000;
const DEFAULT_RELOAD_TIMEOUT_MS = 30_000;

/** Options of {@link waitForVisible}. */
export interface VisibleWaitOptions {
  /** Screen marker named in the error when the ceiling is hit. */
  label: string;
  /** Hang guard, not a delay: the wait ends as soon as the state is there. */
  timeoutMs?: number;
}

/** Options of {@link waitForColdBoot}; the retry has its own budget. */
export interface ColdBootWaitOptions extends VisibleWaitOptions {
  /** Budget of the second attempt, after the reload. */
  retryTimeoutMs?: number;
}

/** Options of {@link waitForFontsReady}. */
export interface FontsWaitOptions {
  /** Hang guard for a font request that never answers. */
  timeoutMs?: number;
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
    // Covers every refusal (closed page, destroyed context, navigation),
    // not just a timeout; the original error stays in `cause`.
    throw new Error(
      `waitForVisible(${options.label}): marker did not become visible ` +
        `(budget ${timeoutMs} ms): ${String(error)}`,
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
 * All three budgets (first marker, reload, second marker) are ceilings
 * against a hung app. Nothing here sleeps for a guessed number of
 * milliseconds.
 */
export async function waitForColdBoot(
  page: Page,
  ready: Locator,
  options: ColdBootWaitOptions,
): Promise<void> {
  const timeoutMs = options.timeoutMs ?? DEFAULT_VISIBLE_TIMEOUT_MS;
  try {
    await waitForVisible(ready, { ...options, timeoutMs });
    return;
  } catch (firstError) {
    if (!(await hasStoredSession(page))) {
      throw new Error(
        `waitForColdBoot(${options.label}): no stored session after ` +
          `${timeoutMs} ms — not a session-migration race; ` +
          `refusing a blind reload`,
        { cause: firstError },
      );
    }
  }

  // The runner sets no action/navigation timeout, so `reload` would wait
  // forever on an app server that never answers. This is a hang guard.
  await page.reload({
    waitUntil: "domcontentloaded",
    timeout: DEFAULT_RELOAD_TIMEOUT_MS,
  });
  await waitForVisible(ready, {
    label: options.label,
    timeoutMs: options.retryTimeoutMs ?? DEFAULT_RETRY_TIMEOUT_MS,
  });
}

/**
 * Waits for the browser's font set to finish loading. A fixed "fonts settle"
 * sleep either wastes time on a fast machine or shoots before the webfonts
 * land on a slow one; `document.fonts.ready` marks the state directly.
 *
 * Call it AFTER the screen marker is visible: `fonts.ready` covers the
 * loads started so far, not a webfont introduced 300 ms later. The ceiling
 * is a hang guard for a font request that never answers — `page.evaluate`
 * has no default timeout.
 */
export async function waitForFontsReady(
  page: Page,
  options: FontsWaitOptions = {},
): Promise<void> {
  const timeoutMs = options.timeoutMs ?? DEFAULT_FONTS_TIMEOUT_MS;
  let guard: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      page.evaluate(() => document.fonts.ready.then(() => undefined)),
      new Promise<never>((_resolve, reject) => {
        guard = setTimeout(
          () =>
            reject(
              new Error(
                `waitForFontsReady: document.fonts.ready did not settle within ${timeoutMs} ms`,
              ),
            ),
          timeoutMs,
        );
      }),
    ]);
  } finally {
    if (guard !== undefined) clearTimeout(guard);
  }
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
