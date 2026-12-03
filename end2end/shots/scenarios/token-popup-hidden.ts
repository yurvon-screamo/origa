import { expect, type Locator, type Page } from "@playwright/test";

import type { ShotSink } from "../types.ts";
import {
  closePopup,
  gotoSoon,
  normalizeSurface,
  openToken,
  settlePopup,
} from "./token-popup.ts";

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
 * Reopen a token and prove its offer state. The verdict itself is the
 * proof: `visible` means an enabled button was observed, `hidden` means
 * the button stayed absent with the report rendered (the Checking row
 * always keeps a disabled button in the DOM, so absence is resolved
 * InDeck, never a still-reading popup). `checkingSeen` is logged
 * evidence, not a gate — on a fast read it resolves before first paint.
 */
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
 * settle its own token.
 *
 * Candidacy control: the deck word equals its card's dictionary form,
 * and the accepted token is the example token whose normalized surface
 * is exactly that word — the popup's grammar-label block (rendered for
 * grammar tokens: particles, auxiliaries) rejects the word. A token
 * without the action row for candidacy reasons can never pose as
 * InDeck. What remains unverifiable from the DOM is whether a
 * same-surface vocabulary token is tagged otherwise in one exotic
 * sentence — the `visible` step of the same run fails loudly if the
 * action row never renders at all, and the `after` frame carries the
 * in-session candidacy proof (its button was observed before the
 * click).
 *
 * Returns true when the hidden frame was captured.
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
  const surface = await findSurfaceByText(page, deckWord);
  const opened =
    surface === null ? false : await openToken(page, surface, deckWord);
  const settled = opened ? await settlePopup(page).catch(() => null) : null;
  if (settled !== null) {
    // Candidacy control: a grammar label in the popup means a grammar
    // token (particle, auxiliary) — its action row never renders, so a
    // hidden verdict on it would be vacuous. The verdict is accepted
    // only for a popup without the grammar block.
    const grammar = await page
      .locator(".token-popup .token-popup-grammar")
      .count();
    await closePopup(page);
    console.warn(
      `[shots:token-popup-add] hidden try ${deckWord}: opened=${opened} verdict=${settled.verdict} checking=${settled.checkingSeen} grammar=${grammar}`,
    );
    if (settled.verdict !== "hidden" || grammar > 0) {
      if (grammar > 0 && settled.verdict === "hidden") {
        console.warn(
          `[shots:token-popup-add] hidden skip ${deckWord}: grammar token, not a quick-add candidate`,
        );
      }
      return false;
    }
    if (!(await openToken(page, surface!, deckWord))) {
      return false;
    }
    await sink.shot("token-popup-add-hidden", {
      marker: "token-popup-report",
    });
    await closePopup(page);
    return true;
  }
  if (opened) {
    const html = await page
      .locator(".token-popup")
      .first()
      .innerHTML()
      .catch(() => "(no popup)");
    console.warn(
      `[shots:token-popup-add] popup dump for ${deckWord}: ${html.slice(0, 500)}`,
    );
    await closePopup(page);
  }
  console.warn(
    `[shots:token-popup-add] hidden try ${deckWord}: opened=${opened} verdict=none`,
  );
  return false;
}

/** Word links of the deck grid — vocabulary words, in the deck by
 * construction. The href carries the clean word form. */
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
