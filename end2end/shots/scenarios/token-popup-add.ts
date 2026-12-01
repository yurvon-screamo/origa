import { expect, type Locator, type Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import {
  closePopup,
  gotoSoon,
  normalizeSurface,
  openToken,
  settlePopup,
  type Settlement,
} from "./token-popup.ts";

/**
 * The quick-add action of the token popup (uwuwu#1799): hidden for a word
 * already in the deck, offered for a word outside it, gone again right
 * after the click — without reloading the screen.
 *
 * States are deterministic, never luck-of-draw: `hidden` settles on the
 * detail page of a word read from the deck grid (in the deck by
 * construction); `visible` on detail pages of words above the N4 deck
 * (`あいかわらず`, fallback `曖昧`); `after` reopens the same token once
 * the use case has completed. See `docs/ui-screenshots` for the frames.
 */
export const tokenPopupAddScenario: ShotScenario = {
  ...descriptors["token-popup-add"],
  async run({ page }: ShotContext, sink: ShotSink) {
    await captureHiddenState(page, sink);
    console.warn("[shots:token-popup-add] hidden captured");
    await captureVisibleAndAddedState(page, sink);
    console.warn("[shots:token-popup-add] visible+after captured");
  },
};

/**
 * One scan attempt on a single surface: open its popup and settle it.
 * Returns the observed verdict, or null when the token never produced a
 * readable popup state.
 */
async function trySurface(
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
type ScanState = {
  settled: Map<string, "hidden" | "visible">;
  wanted: "hidden" | "visible";
  deadline: number;
  budget: number;
  clicks: number;
};

async function scanRound(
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
      continue;
    }
    scan.settled.set(text, settledState.verdict);
    if (settledState.verdict === scan.wanted && settledState.checkingSeen) {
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

async function findToken(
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
async function findSurfaceByText(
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
 * The add button is gone for a word already in the deck: open its detail
 * page and settle its own token. A particle could never prove the fix —
 * its row never renders — so only the deck word's own token counts.
 */
async function readDeckWords(page: Page, limit: number): Promise<string[]> {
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
    const word = href === null ? "" : decodeURIComponent(href.split("/").pop() ?? "");
    if (word !== "") {
      words.push(word);
    }
  }
  return words;
}

/**
 * The add button is gone for a word already in the deck: open each deck
 * word's detail page and settle its own token. The first word whose popup
 * resolves to hidden with an observed Checking wins the frame — a later
 * grid word may carry a surface/base mismatch (e.g. kana surface vs kanji
 * dictionary form), which settles visible and is skipped, not hidden.
 */
async function captureHiddenState(page: Page, sink: ShotSink): Promise<void> {
  const deckWords = await readDeckWords(page, 8);
  console.warn(`[shots:token-popup-add] deck words ${deckWords.join(",")}`);
  for (const deckWord of deckWords) {
    await gotoSoon(page, `/words/${encodeURIComponent(deckWord)}`);
    await page
      .getByTestId("word-detail")
      .waitFor({ state: "visible", timeout: 30_000 });
    const examples = await page.getByTestId("word-detail-example").count();
    const tokens = await page.locator(".token-word .token-surface").count();
    const surface = tokens === 0 ? null : await findSurfaceByText(page, deckWord);
    const opened = surface === null ? false : await openToken(page, surface, deckWord);
    const settledState = opened ? await settlePopup(page).catch(() => null) : null;
    if (settledState === null && opened) {
      const html = await page
        .locator(".token-popup")
        .first()
        .innerHTML()
        .catch(() => "(no popup)");
      console.warn(
        `[shots:token-popup-add] popup dump for ${deckWord}: ${html.slice(0, 2000)}`,
      );
    }
    await closePopup(page);
    console.warn(
      `[shots:token-popup-add] hidden try ${deckWord}: examples=${examples} tokens=${tokens} opened=${opened} verdict=${settledState?.verdict ?? "none"} checking=${settledState?.checkingSeen ?? false}`,
    );
    if (
      settledState !== null &&
      settledState.verdict === "hidden" &&
      settledState.checkingSeen
    ) {
      await openToken(page, surface!, deckWord);
      await sink.shot("token-popup-add-hidden", {
        marker: "token-popup-report",
      });
      await closePopup(page);
      return;
    }
  }
  throw new Error("no deck word settled as hidden with observed resolution");
}

/**
 * The dictionary form the quick-add flow files the card under: the base
 * line of the open popup when shown, else the surface text. A shown base
 * line carries CJK (the dictionary form); a kana-only line on a kanji
 * surface is the reading, and the target stays the surface.
 */
async function resolveTarget(page: Page, surfaceText: string): Promise<string> {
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
async function gridSearchCount(page: Page, query: string): Promise<number> {
  await gotoSoon(page, "/words");
  await page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  await page.getByTestId("words-search-input").fill(query);
  await page.waitForTimeout(2_000);
  return await page.getByTestId("words-card-item").count();
}

/**
 * The add button is offered for a word outside the deck; clicking it and
 * reopening the same token shows the deck state without a reload. The
 * chain visible → click → completed use case → hidden on a fresh read IS
 * the proof: `visible` means the deck lacked the target, `hidden` on
 * reopen means the click wrote it — the button is gone, so no second
 * card can be created; the grid search confirms exactly one card exists.
 */
type VisibleOffer = {
  candidate: string;
  word: string;
  target: string;
};

/**
 * An offered token on a word page above the N4 deck: the sentences use
 * unconstrained vocabulary, so an out-of-deck token is the norm rather
 * than luck. The resolved dictionary target must have no card yet.
 */
async function findVisibleOffer(page: Page): Promise<VisibleOffer> {
  const candidates = ["あいかわらず", "曖昧"];
  for (const candidate of candidates) {
    await gotoSoon(page, `/words/${encodeURIComponent(candidate)}`);
    await page
      .getByTestId("word-detail")
      .waitFor({ state: "visible", timeout: 30_000 })
      .catch(() => undefined);
    if ((await page.getByTestId("word-detail").count()) === 0) {
      continue;
    }
    await page
      .locator(".token-word .token-surface")
      .first()
      .waitFor({ state: "visible", timeout: 60_000 })
      .catch(() => undefined);
    if ((await page.locator(".token-word .token-surface").count()) === 0) {
      continue;
    }
    await page.waitForTimeout(3_000);
    let found: { surface: Locator; text: string };
    try {
      found = await findToken(page, "visible");
    } catch {
      continue;
    }
    const target = await resolveTarget(page, found.text);
    if ((await gridSearchCount(page, target)) !== 0) {
      continue;
    }
    return { candidate, word: found.text, target };
  }
  throw new Error("no out-of-deck token on the candidate detail pages");
}

/** Reopen a token and prove its offer state. `requireChecking` demands the
 * witnessed Checking→verdict transition; the after-click reopen drops it —
 * completion was already proven by the persisted card, and the reopen
 * starts from a stale InDeck idle so the first sighting is absence. */
async function expectOfferState(
  page: Page,
  word: string,
  wanted: "hidden" | "visible",
  requireChecking: boolean,
): Promise<void> {
  const surface = await findSurfaceByText(page, word);
  expect(surface, "token present").not.toBeNull();
  expect(await openToken(page, surface!, word)).toBe(true);
  const settledState = await settlePopup(page);
  expect(settledState, "popup settled").not.toBeNull();
  expect(settledState!.verdict, `offer is ${wanted}`).toBe(wanted);
  if (requireChecking) {
    expect(settledState!.checkingSeen, "resolution observed").toBe(true);
  }
}

/**
 * Wait until the detail page shows card actions for the word: the page
 * reads the repository on mount, so visible actions prove the use case
 * (including its local write) has finished.
 */
async function waitForPersistedCard(page: Page, target: string): Promise<void> {
  const landed = Date.now() + 60_000;
  for (;;) {
    await gotoSoon(page, `/words/${encodeURIComponent(target)}`);
    await page
      .getByTestId("word-detail")
      .waitFor({ state: "visible", timeout: 30_000 })
      .catch(() => undefined);
    if (
      await page
        .getByTestId("word-detail-actions")
        .isVisible()
        .catch(() => false)
    ) {
      return;
    }
    if (Date.now() > landed) {
      throw new Error(`use case did not persist a card for ${target}`);
    }
    await page.waitForTimeout(3_000);
  }
}

async function captureVisibleAndAddedState(
  page: Page,
  sink: ShotSink,
): Promise<void> {
  const { candidate, word, target } = await findVisibleOffer(page);
  console.warn(`[shots:token-popup] visible token ${word} target ${target}`);

  // Back on the candidate page: reopen the token, verify the offer is
  // still up, and capture it before the click below consumes it.
  await gotoSoon(page, `/words/${encodeURIComponent(candidate)}`);
  await page
    .locator(".token-word .token-surface")
    .first()
    .waitFor({ state: "visible", timeout: 60_000 });
  await expectOfferState(page, word, "visible", true);
  await sink.shot("token-popup-add-visible", {
    marker: "token-popup-add-word",
  });

  await page.getByTestId("token-popup-add-word").click();
  await waitForPersistedCard(page, target);

  // Reopen on the candidate page: `Adding` is long over (the card is
  // persisted above), so the gate performs a fresh repository read here.
  await gotoSoon(page, `/words/${encodeURIComponent(candidate)}`);
  await page
    .locator(".token-word .token-surface")
    .first()
    .waitFor({ state: "visible", timeout: 60_000 });
  await expectOfferState(page, word, "hidden", false);
  await sink.shot("token-popup-add-after", { marker: "token-popup-report" });
  await closePopup(page);

  expect(await gridSearchCount(page, target), "exactly one card").toBe(1);
}
