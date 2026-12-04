import { expect, type Page } from "@playwright/test";

import { waitForUserRecordWrite } from "../../helpers/syncwait.ts";
import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import { closePopup, gotoSoon, openToken, settlePopup } from "./token-popup.ts";
import {
  captureHiddenState,
  expectOfferState,
  findSurfaceByText,
} from "./token-popup-hidden.ts";

/**
 * The quick-add action of the token popup (uwuwu#1799): hidden for a word
 * already in the deck, offered for a word outside it, gone again right
 * after the click — without reloading the screen.
 *
 * States are deterministic, never luck-of-draw: `hidden` settles on the
 * detail page of a word read from the deck grid (in the deck by
 * construction, candidacy controlled via the popup's grammar block);
 * `visible` settles on the detail page of a word above the N4 deck — the
 * word's own token is the out-of-deck candidate, and
 * `expectOfferState` fails loudly if that assumption ever breaks; the
 * `after` chain reopens the same page's token in-page. See
 * `docs/ui-screenshots` for the frames.
 */
export const tokenPopupAddScenario: ShotScenario = {
  ...descriptors["token-popup-add"],
  async run({ page }: ShotContext, sink: ShotSink) {
    // Hidden first: for a deck word the absence verdict needs no
    // mechanism proof beyond itself (a candidate popup without a button
    // after a resolved read can only be InDeck — Checking always keeps
    // its disabled button in the DOM). The visible step afterwards would
    // fail loudly on a dead render path, so a wrong hidden frame can
    // never ship green.
    await captureHiddenState(page, sink);
    console.warn("[shots:token-popup-add] hidden captured");
    await captureVisibleAndAddedState(page, sink);
    console.warn("[shots:token-popup-add] visible+after captured");
  },
};

/**
 * Every spelling the use case may have filed the card under: the surface
 * text and every reading/base line the popup showed. The first search
 * match names the stored form.
 */
async function candidateForms(page: Page, word: string): Promise<string[]> {
  const readings = await page
    .locator(".token-popup .token-popup-reading")
    .allTextContents()
    .catch(() => [] as string[]);
  const forms = new Set([word]);
  for (const reading of readings) {
    const text = reading.trim();
    if (text !== "") {
      forms.add(text);
    }
  }
  return [...forms];
}

/** Opens a candidate word page and waits for its example tokens. */
async function openCandidateTokens(
  page: Page,
  candidate: string,
): Promise<boolean> {
  await gotoSoon(page, `/words/${encodeURIComponent(candidate)}`);
  await page
    .locator(".token-word .token-surface")
    .first()
    .waitFor({ state: "visible", timeout: 60_000 })
    .catch(() => undefined);
  return (await page.locator(".token-word .token-surface").count()) > 0;
}

/**
 * The proof tail of one token, in-page throughout. The use case is
 * complete when its sync push lands on the server (the network witness
 * works even while the page's main thread is busy deflating the
 * multi-megabyte push payload — in-page probes would stall with it).
 * Then the SAME page's token is reopened — no navigation between the
 * click and the hidden verdict — and the /words search counter proves
 * exactly one card. The breadcrumb walk to /words happens only after
 * the `after` frame: the SPA nav keeps the WASM instance alive, a full
 * reload here would drop the fresh card from the session.
 */
async function completeQuickAddProof(ctx: {
  page: Page;
  sink: ShotSink;
  word: string;
  forms: string[];
  remoteWrite: Promise<{ ok: () => boolean; status: () => number }>;
}): Promise<void> {
  const write = await ctx.remoteWrite;
  expect(
    write.ok(),
    "the quick-add sync push must complete (use case finished)",
  ).toBe(true);
  console.warn("[shots:token-popup-add] sync push landed");

  // Reopen in-page: the token surface from the click is still mounted,
  // the gate performs a fresh repository read and the button is gone —
  // this frame IS the no-reload post-completion state.
  const reopened = await findSurfaceByText(ctx.page, ctx.word);
  if (reopened === null || !(await openToken(ctx.page, reopened, ctx.word))) {
    throw new Error("could not reopen the token after the click");
  }
  const settled = await settlePopup(ctx.page).catch(() => null);
  expect(
    settled?.verdict,
    "reopen must settle hidden: the gate re-read the deck and saw the new card",
  ).toBe("hidden");
  await ctx.sink.shot("token-popup-add-after", {
    marker: "token-popup-report",
  });
  await closePopup(ctx.page);

  // The detail page's breadcrumb link SPA-navigates to the list. The
  // breadcrumb anchor carries no test-id — the href is its only stable
  // marker.
  await ctx.page.locator('a[href="/words"]').first().click();
  await ctx.page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  // The list renders a pagination window (ListUiStore.visible_count), so
  // the raw grid cannot be scanned for the new card — the words SEARCH
  // filters the whole deck, which is the counter to assert on. Grid rows
  // render furigana parens (迚(トテ)も) — match normalized. The filter is
  // debounced and the grid re-renders asynchronously, so every read
  // waits until the row count holds steady for a second — a fixed sleep
  // would race the render, and a single count would race the debounce.
  const items = ctx.page.getByTestId("words-card-item");
  const settledCount = async (): Promise<number> => {
    let stable = await items.count();
    let stableSince = Date.now();
    const deadline = Date.now() + 15_000;
    while (Date.now() < deadline) {
      await ctx.page.waitForTimeout(300);
      const now = await items.count();
      if (now !== stable) {
        stable = now;
        stableSince = Date.now();
      } else if (Date.now() - stableSince >= 1_000) {
        break;
      }
    }
    return stable;
  };
  await settledCount();
  let stored: string | undefined;
  let count = 0;
  for (const form of ctx.forms) {
    await ctx.page.getByTestId("words-search-input").fill(form);
    count = await settledCount();
    console.warn(`[shots:token-popup-add] search "${form}" -> ${count}`);
    if (count > 0) {
      stored = form;
      break;
    }
  }
  if (stored === undefined) {
    throw new Error("the persisted card is not in the words search");
  }
  expect(count, "exactly one card for the added word").toBe(1);
  console.warn(`[shots:token-popup-add] counter proof: 1 card for ${stored}`);
}

/**
 * One token through the whole chain: verify the offer, capture it,
 * click, wait for the sync push, reopen in-page hidden, capture
 * `after`, and prove exactly one card exists. Any broken link throws —
 * nothing here is skippable.
 */
async function attemptToken(ctx: {
  page: Page;
  sink: ShotSink;
  word: string;
}): Promise<void> {
  await expectOfferState(ctx.page, ctx.word, "visible");
  await ctx.sink.shot("token-popup-add-visible", {
    marker: "token-popup-add-word",
  });
  const forms = await candidateForms(ctx.page, ctx.word);
  // Registered BEFORE the click (a fast push would slip past otherwise);
  // the catch guard only prevents an unhandled rejection if a later
  // step throws before this promise is awaited.
  const remoteWrite = waitForUserRecordWrite(ctx.page, 600_000);
  void remoteWrite.catch(() => undefined);

  await ctx.page.getByTestId("token-popup-add-word").click();
  // The click must close the popup: that proves the callback ran and the
  // use case was fired (a missed click would time out above instead).
  await ctx.page
    .locator(".token-popup")
    .waitFor({ state: "hidden", timeout: 10_000 });
  await completeQuickAddProof({
    page: ctx.page,
    sink: ctx.sink,
    word: ctx.word,
    forms,
    remoteWrite,
  });
}

async function captureVisibleAndAddedState(
  page: Page,
  sink: ShotSink,
): Promise<void> {
  // The word's own token is the out-of-deck candidate by construction:
  // the seeded deck is N4 vocabulary, the target word is above it — and
  // expectOfferState inside attemptToken fails loudly if that assumption
  // ever breaks.
  for (const candidate of ["あいかわらず", "曖昧"]) {
    if (!(await openCandidateTokens(page, candidate))) {
      continue;
    }
    await attemptToken({ page, sink, word: candidate });
    return;
  }
  throw new Error("no candidate completed the visible-click-hidden chain");
}
