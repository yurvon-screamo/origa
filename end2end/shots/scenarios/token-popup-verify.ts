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
 * Verifies the offer state of a token's popup: `visible` needs an
 * enabled action button; `hidden` needs a resolved `in-deck` state and
 * sustained button absence with the report rendered. `Adding` also
 * hides the button, so the state attribute is part of the `hidden`
 * contract — not just the DOM absence.
 */
export async function expectOfferState(
  page: Page,
  word: string,
  wanted: "hidden" | "visible",
): Promise<void> {
  const surface = await findSurfaceByText(page, word);
  expect(surface, "token present").not.toBeNull();
  expect(await openToken(page, surface!, word)).toBe(true);
  if (wanted === "hidden") {
    await page
      .locator('.token-popup[data-deck-state="in-deck"]')
      .waitFor({ state: "attached", timeout: 15_000 });
  }
  const settledState = await settlePopup(page);
  expect(settledState, "popup settled").not.toBeNull();
  expect(settledState!.verdict, `offer is ${wanted}`).toBe(wanted);
  console.warn(
    `[shots:token-popup-add] offer ${wanted} checking=${settledState!.checkingSeen}`,
  );
}

/**
 * One deck word as the hidden proof: its detail page is opened and the
 * example token matching the card's dictionary form is settled.
 *
 * Candidacy control: the popup's grammar-label block identifies grammar
 * tokens (particles, auxiliaries), whose action row never renders —
 * such a hidden verdict would be vacuous. Boundary: `token_has_popup`
 * also opens a verified particle carrying a translation but no grammar
 * label; on a seeded deck that token could only be the particle card
 * itself, so it is unreachable here. The `visible` step of the same
 * run fails loudly if the row never renders at all; the `after` step
 * proves hidden on a button previously observed in-session.
 *
 * Returns true when the hidden frame was captured.
 */
async function tryHiddenWord(
  page: Page,
  sink: ShotSink,
  deckWord: string,
): Promise<boolean> {
  await gotoSoon(page, `/words/${encodeURIComponent(deckWord)}`);
  await page
    .getByTestId("word-detail")
    .waitFor({ state: "visible", timeout: 30_000 });
  // Tokens render after the tokenizer dictionary settles — a cold CDN
  // run may take a while.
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

/** Vocabulary word links of the deck grid — cards are in the deck by
 * construction; the href carries the clean word form. */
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
    const word =
      href === null ? "" : decodeURIComponent(href.split("/").pop() ?? "");
    if (word !== "") {
      words.push(word);
    }
  }
  return words;
}

/** Captures the hidden frame on the first deck word that settles. */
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
