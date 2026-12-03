import { expect, type Locator, type Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import { waitForUserRecordWrite } from "../../helpers/syncwait.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import {
  closePopup,
  gotoSoon,
  normalizeSurface,
  openToken,
  settlePopup,
} from "./token-popup.ts";
import {
  captureHiddenState,
  expectOfferState,
  findSurfaceByText,
  findToken,
  gridSearchCount,
  resolveTarget,
} from "./token-popup-scan.ts";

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
 * The add button is gone for a word already in the deck: open its detail
 * page and settle its own token. A particle could never prove the fix —
 * its row never renders — so only the deck word's own token counts.
 */

/**
 * The add button is gone for a word already in the deck: open each deck
 * word's detail page and settle its own token. The first word whose popup
 * resolves to hidden with an observed Checking wins the frame — a later
 * grid word may carry a surface/base mismatch (e.g. kana surface vs kanji
 * dictionary form), which settles visible and is skipped, not hidden.
 */

/**
 * The add button is offered for a word outside the deck; clicking it and
 * reopening the same token shows the deck state without a reload. The
 * chain visible → click → completed use case → hidden on a fresh read IS
 * the proof: `visible` means the deck lacked the target, `hidden` on
 * reopen means the click wrote it — the button is gone, so no second
 * card can be created; the grid search confirms exactly one card exists.
 */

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

/** Total stored cards on the /words grid (no search filter). */
async function gridCountAll(page: Page): Promise<number> {
  await gotoSoon(page, "/words");
  await page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  return await page.getByTestId("words-card-item").count();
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
 * One token through the whole chain: verify the offer, capture it, click,
 * wait for the persisted card, reopen hidden, capture `after`, and prove
 * exactly one card exists. Returns "done" on full proof; "skip" when the
  // token turns out unsuitable (stored under another spelling while the
  // gate honestly still offers it). Throws when the click wrote nothing.
 */
/**
 * The whole proof tail of one token, in-page wherever the product is
 * in-page: wait for the persisted card, reopen the token (the gate
 * re-reads the deck → hidden), capture the `after` frame, then walk to
 * /words through the SPA nav (a full reload would race the in-flight
 * sync and drop the fresh card from the session) and prove exactly one
 * card via the words search counter.
 */
async function completeQuickAddProof(ctx: {
  page: Page;
  sink: ShotSink;
  candidate: string;
  word: string;
  forms: string[];
  remoteWrite: Promise<{ ok: () => boolean; status: () => number }>;
}): Promise<void> {
  // The use case is complete when its save_sync lands on the server:
  // the network-level witness (Playwright's response event) works even
  // while the page's main thread is busy deflating the multi-megabyte
  // push payload — in-page probes would stall with it.
  const write = await ctx.remoteWrite;
  expect(
    write.ok(),
    "the quick-add sync push must complete (use case finished)",
  ).toBe(true);
  console.warn("[shots:token-popup-add] sync push landed");

  // Reopen in-page: the gate performs a fresh repository read and the
  // button is gone — this frame IS the post-completion state.
  await openCandidateTokens(ctx.page, ctx.candidate);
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

  // The reviewer's counter proof, without leaving the SPA: sidebar nav
  // keeps the WASM instance (and the card-bearing user) alive.
  // The detail page's breadcrumb link SPA-navigates to the list (a full
  // reload here would race the in-flight sync and drop the fresh card
  // from the session). The breadcrumb anchor carries no test-id — the
  // href is its only stable marker.
  await ctx.page.locator('a[href="/words"]').first().click();
  await ctx.page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  // The list renders a pagination window (ListUiStore.visible_count), so
  // the raw grid cannot be scanned for the new card — the words SEARCH
  // filters the whole deck, which is the counter to assert on. Grid rows
  // render furigana parens (迚(トテ)も) — match normalized.
  let stored: string | undefined;
  let count = 0;
  for (const form of ctx.forms) {
    await ctx.page.getByTestId("words-search-input").fill(form);
    await ctx.page.waitForTimeout(2_000);
    count = await ctx.page.getByTestId("words-card-item").count();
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

async function attemptToken(ctx: {
  page: Page;
  sink: ShotSink;
  candidate: string;
  word: string;
}): Promise<"done" | "skip"> {
  const beforeCount = await gridCountAll(ctx.page);
  await openCandidateTokens(ctx.page, ctx.candidate);
  await expectOfferState(ctx.page, ctx.word, "visible");
  await ctx.sink.shot("token-popup-add-visible", {
    marker: "token-popup-add-word",
  });
  const forms = await candidateForms(ctx.page, ctx.word);
  // Registered BEFORE the click (a fast push would slip past otherwise).
  const remoteWrite = waitForUserRecordWrite(ctx.page, 600_000);

  await ctx.page.getByTestId("token-popup-add-word").click();
  // The click must close the popup: that proves the callback ran and the
  // use case was fired (a missed click would time out above instead).
  await ctx.page
    .locator(".token-popup")
    .waitFor({ state: "hidden", timeout: 10_000 });
  await completeQuickAddProof({
    page: ctx.page,
    sink: ctx.sink,
    candidate: ctx.candidate,
    word: ctx.word,
    forms,
    remoteWrite,
  });
  return "done";
}

async function captureVisibleAndAddedState(
  page: Page,
  sink: ShotSink,
): Promise<void> {
  // Try tokens until one proves the whole chain: visible offer, click,
  // persisted card, reopened hidden, exactly one card. A token whose card
  // lands under another spelling (kana surface vs kanji dictionary form)
  // is skipped as unsuitable — not failed — since the gate honestly still
  // offers it.
  const tried = new Set<string>();
  const candidates = ["あいかわらず", "曖昧"];
  for (const candidate of candidates) {
    if (!(await openCandidateTokens(page, candidate))) {
      continue;
    }
    for (let attempt = 0; attempt < 3; attempt++) {
      let found: { surface: Locator; text: string };
      try {
        found = await findToken(page, "visible", 60, 180_000, [...tried]);
      } catch {
        break;
      }
      const word = found.text;
      tried.add(word);
      if ((await gridSearchCount(page, word)) !== 0) {
        continue;
      }
      if ((await attemptToken({ page, sink, candidate, word })) === "done") {
        return;
      }
    }
  }
  throw new Error("no token completed the visible-click-hidden chain");
}
