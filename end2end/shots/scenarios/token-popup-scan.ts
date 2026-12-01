import type { Locator, Page } from "@playwright/test";

import {
  closePopup,
  normalizeSurface,
  openToken,
  settlePopup,
  type Settlement,
} from "./token-popup.ts";

/**
 * One scan attempt on a single surface: open its popup and settle it.
 * Returns the observed verdict, or null when the token never produced a
 * readable popup state.
 */
export async function trySurface(
  page: Page,
  surface: Locator,
  text: string,
): Promise<Settlement | null> {
  const opened = await openToken(page, surface, text);
  const settledState = opened
    ? await settlePopup(page).catch(() => null)
    : null;
  await closePopup(page);
  return settledState;
}

/**
 * Clicks through token surfaces until `wanted` settles with an observed
 * resolution. Texts are compared normalized; already-settled texts are
 * skipped. Throws when nothing settles in budget — a timeout-hidden is
 * never returned, so the scan cannot pass on an unread deck.
 */
/**
 * One scan round over the currently rendered token surfaces. Returns the
 * first surface settling as `wanted` with an observed resolution, plus
 * the updated click count.
 */
export type ScanState = {
  settled: Map<string, "hidden" | "visible">;
  wanted: "hidden" | "visible";
  deadline: number;
  budget: number;
  clicks: number;
};

export async function scanRound(
  page: Page,
  scan: ScanState,
): Promise<{
  found: { surface: Locator; text: string } | null;
  clicks: number;
}> {
  const surfaces = page.locator(".token-word .token-surface");
  const count = await surfaces.count();
  for (
    let index = 0;
    index < count && scan.clicks < scan.budget && Date.now() < scan.deadline;
    index++
  ) {
    const surface = surfaces.nth(index);
    const raw =
      (await surface.textContent({ timeout: 3_000 }).catch(() => null)) ?? "";
    const text = normalizeSurface(raw);
    if (text === "") {
      continue;
    }
    const prior = scan.settled.get(text);
    if (prior !== undefined && prior !== scan.wanted) {
      continue;
    }
    scan.clicks++;
    const settledState = await trySurface(page, surface, text);
    if (settledState === null) {
      const html = await page
        .locator(".token-popup")
        .first()
        .innerHTML()
        .catch(() => "(no popup)");
      console.warn(
        `[shots:token-popup] inconclusive ${text}: ${html.slice(0, 200)}`,
      );
      continue;
    }
    scan.settled.set(text, settledState.verdict);
    // checkingSeen is logged evidence, not a gate: on a fast read the
    // Checking row resolves before the first poll. Soundness comes from
    // the DOM rule in settlePopup (a deadline never yields hidden) plus
    // the visible-first ordering of this scenario.
    if (settledState.verdict === scan.wanted) {
      if (await openToken(page, surface, text)) {
        return { found: { surface, text }, clicks: scan.clicks };
      }
    }
  }
  await surfaces
    .nth(Math.max(count - 1, 0))
    .scrollIntoViewIfNeeded({ timeout: 3_000 })
    .catch(() => undefined);
  await page.waitForTimeout(1_500);
  return { found: null, clicks: scan.clicks };
}

export async function findToken(
  page: Page,
  wanted: "hidden" | "visible",
  budget = 60,
  timeoutMs = 300_000,
): Promise<{ surface: Locator; text: string }> {
  const scan: ScanState = {
    settled: new Map<string, "hidden" | "visible">(),
    wanted,
    deadline: Date.now() + timeoutMs,
    budget,
    clicks: 0,
  };
  for (
    let round = 0;
    round < 6 && scan.clicks < scan.budget && Date.now() < scan.deadline;
    round++
  ) {
    const scanned = await scanRound(page, scan);
    scan.clicks = scanned.clicks;
    if (scanned.found !== null) {
      return scanned.found;
    }
  }
  throw new Error(`no token settled as ${wanted} after ${scan.clicks} opens`);
}

/** First word card of the deck grid — a vocabulary word, in the deck by
 * construction. The href carries the clean word form. */
/** Finds the token with this exact (normalized) text on the current page. */
export async function findSurfaceByText(
  page: Page,
  word: string,
): Promise<Locator | null> {
  const surfaces = page.locator(".token-word .token-surface");
  const count = await surfaces.count();
  for (let index = 0; index < count; index++) {
    const surface = surfaces.nth(index);
    const raw =
      (await surface.textContent({ timeout: 3_000 }).catch(() => null)) ?? "";
    if (normalizeSurface(raw) === word) {
      return surface;
    }
  }
  return null;
}
