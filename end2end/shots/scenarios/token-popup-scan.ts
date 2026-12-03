import { expect, type Locator, type Page } from "@playwright/test";

import type { ShotSink } from "../types.ts";
import {
  closePopup,
  gotoSoon,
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
  skip: string[] = [],
): Promise<{ surface: Locator; text: string }> {
  // Tried texts enter the map as settled-otherwise, so the scan passes
  // over them. Only sound for wanted === "visible" (the sole caller):
  // "hidden" entries are skipped, never returned as matches.
  const scan: ScanState = {
    settled: new Map<string, "hidden" | "visible">(
      skip.map((text) => [text, "hidden"] as const),
    ),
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

/**
 * The dictionary form the quick-add flow files the card under: the base
 * line of the open popup when shown, else the surface text. A shown base
 * line carries CJK (the dictionary form); a kana-only line on a kanji
 * surface is the reading, and the target stays the surface.
 */
export async function resolveTarget(
  page: Page,
  surfaceText: string,
): Promise<string> {
  const lines = await page
    .locator(".token-popup .token-popup-reading")
    .allTextContents();
  const cjk = /[㐀-䶿一-鿿]/;
  if (lines.length === 0) {
    return surfaceText;
  }
  const last = (lines[lines.length - 1] ?? "").trim();
  if (lines.length > 1) {
    return last === "" ? surfaceText : last;
  }
  if (cjk.test(last)) {
    return last;
  }
  return cjk.test(surfaceText) ? surfaceText : last;
}
/** Cards matching a grid search query — the creation proof that survives
 * pagination, since the filter narrows the grid to the word. */
export async function gridSearchCount(
  page: Page,
  query: string,
): Promise<number> {
  await gotoSoon(page, "/words");
  await page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  await page.getByTestId("words-search-input").fill(query);
  await page.waitForTimeout(2_000);
  return await page.getByTestId("words-card-item").count();
}
/** Reopen a token and prove its offer state. The verdict itself is the
 * proof: `visible` means an enabled button was observed, `hidden` means
 * the button stayed absent with the report rendered (the Checking row
 * always keeps a disabled button in the DOM, so absence is resolved
 * InDeck, never a still-reading popup). `checkingSeen` is logged
 * evidence, not a gate — on a fast read it resolves before first paint. */
export async function expectOfferState(
  page: Page,
  word: string,
  wanted: "hidden" | "visible",
): Promise<void> {
  const surface = await findSurfaceByText(page, word);
  expect(surface, "token present").not.toBeNull();
  expect(await openToken(page, surface!, word)).toBe(true);
  const settledState = await settlePopup(page);
  expect(settledState, "popup settled").not.toBeNull();
  expect(settledState!.verdict, `offer is ${wanted}`).toBe(wanted);
  console.warn(
    `[shots:token-popup-add] offer ${wanted} checking=${settledState!.checkingSeen}`,
  );
}

/**
 * One deck word tried as the hidden proof: open its detail page and
 * settle its own token. Returns true when the hidden frame was captured.
 */
export async function tryHiddenWord(
  page: Page,
  sink: ShotSink,
  deckWord: string,
): Promise<boolean> {
  await gotoSoon(page, `/words/${encodeURIComponent(deckWord)}`);
  await page
    .getByTestId("word-detail")
    .waitFor({ state: "visible", timeout: 30_000 });
  // Example tokens render only after the tokenizer dictionary settles
  // (a cold CDN run can take a while) — wait instead of counting a
  // not-yet-tokenized page as tokenless.
  await page
    .locator(".token-word .token-surface")
    .first()
    .waitFor({ state: "visible", timeout: 60_000 })
    .catch(() => undefined);
  const examples = await page.getByTestId("word-detail-example").count();
  const tokens = await page.locator(".token-word .token-surface").count();
  const surface = tokens === 0 ? null : await findSurfaceByText(page, deckWord);
  const opened =
    surface === null ? false : await openToken(page, surface, deckWord);
  const settled = opened ? await settlePopup(page).catch(() => null) : null;
  if (settled === null && opened) {
    const html = await page
      .locator(".token-popup")
      .first()
      .innerHTML()
      .catch(() => "(no popup)");
    console.warn(
      `[shots:token-popup-add] popup dump for ${deckWord}: ${html.slice(0, 500)}`,
    );
  }
  await closePopup(page);
  console.warn(
    `[shots:token-popup-add] hidden try ${deckWord}: examples=${examples} tokens=${tokens} opened=${opened} verdict=${settled?.verdict ?? "none"} checking=${settled?.checkingSeen ?? false}`,
  );
  if (settled === null || settled.verdict !== "hidden") {
    return false;
  }
  const reopened = await findSurfaceByText(page, deckWord);
  if (reopened === null || !(await openToken(page, reopened, deckWord))) {
    return false;
  }
  const confirmed = await settlePopup(page).catch(() => null);
  await closePopup(page);
  if (confirmed === null || confirmed.verdict !== "hidden") {
    return false;
  }
  if (!(await openToken(page, reopened, deckWord))) {
    return false;
  }
  await sink.shot("token-popup-add-hidden", {
    marker: "token-popup-report",
  });
  await closePopup(page);
  return true;
}

export async function captureHiddenState(
  page: Page,
  sink: ShotSink,
): Promise<void> {
  const deckWords = await readDeckWords(page, 8);
  console.warn(`[shots:token-popup-add] deck words ${deckWords.join(",")}`);
  for (const deckWord of deckWords) {
    if (await tryHiddenWord(page, sink, deckWord)) {
      return;
    }
  }
  throw new Error("no deck word settled as hidden");
}

export async function readDeckWords(
  page: Page,
  limit: number,
): Promise<string[]> {
  await gotoSoon(page, "/words");
  await page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  const links = page.getByTestId("words-card-word-link");
  const count = await links.count();
  expect(count, "the deck has word cards").toBeGreaterThan(0);
  const words: string[] = [];
  for (let index = 0; index < Math.min(count, limit); index++) {
    const href = await links.nth(index).getAttribute("href");
    const word =
      href === null ? "" : decodeURIComponent(href.split("/").pop() ?? "");
    if (word !== "") {
      words.push(word);
    }
  }
  return words;
}
