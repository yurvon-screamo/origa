import { expect, type Page, type Route } from "@playwright/test";

import {
  USER_RECORD_URL,
  waitForUserRecordWrite,
} from "../../helpers/syncwait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import { closePopup, gotoSoon, openToken, settlePopup } from "./token-popup.ts";
import {
  captureHiddenState,
  expectOfferState,
  findSurfaceByText,
} from "./token-popup-verify.ts";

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
 * `end2end/documentation/features/capture/screenshots/` for the frames.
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
 * Captures the post-completion frame on the same page: the network
 * witness proves the sync push landed, then the token reopened here
 * must report `data-add-settled="true"` — a resolved use case, not an
 * in-flight `Adding` — together with `in-deck`. The frame proves the
 * no-reload step of the BDD scenario.
 */
async function capturePostCompletionFrame(ctx: {
  page: Page;
  sink: ShotSink;
  word: string;
  remoteWrite: Promise<{ ok: () => boolean; status: () => number }>;
}): Promise<void> {
  const write = await ctx.remoteWrite;
  expect(
    write.ok(),
    "the quick-add sync push must complete (use case finished)",
  ).toBe(true);
  console.warn("[shots:token-popup-add] sync push landed");

  // The token surface from the click is still mounted; reopening the
  // same element is what makes this a no-reload check.
  const reopened = await findSurfaceByText(ctx.page, ctx.word);
  if (reopened === null || !(await openToken(ctx.page, reopened, ctx.word))) {
    throw new Error("could not reopen the token after the click");
  }
  await ctx.page
    .locator('.token-popup[data-add-settled="true"][data-deck-state="in-deck"]')
    .waitFor({ state: "attached", timeout: 60_000 });
  const settled = await settlePopup(ctx.page).catch(() => null);
  expect(
    settled?.verdict,
    "reopen must settle hidden after the use case returned",
  ).toBe("hidden");
  await ctx.sink.shot("token-popup-add-after", {
    marker: "token-popup-report",
  });
  await closePopup(ctx.page);
}

/**
 * Proves exactly one card exists. The breadcrumb link SPA-navigates to
 * /words, keeping the same session as the frame; a reload was observed
 * to preserve the card too, but is unnecessary here. The list renders
 * a pagination window (ListUiStore.visible_count), so the counter must
 * come from the words SEARCH, which filters the whole deck.
 */
async function proveExactlyOneCard(ctx: {
  page: Page;
  forms: string[];
}): Promise<void> {
  // Scope to the breadcrumb container: the href alone is duplicated by
  // the sidebar (hidden below 1024px but first in the DOM, so `.first()`
  // picks the invisible copy on mobile) and by the mobile bottom bar.
  await ctx.page
    .getByTestId("word-detail-breadcrumbs")
    .locator('a[href="/words"]')
    .click({ timeout: 10_000 });
  await ctx.page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  // Row text renders furigana parens (迚(トテ)も) — try every observed
  // spelling. The list re-renders reactively on input, so a single read
  // can catch a stale count; wait until it holds steady.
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
    await ctx.page
      .getByTestId("words-search-input")
      .fill(form, { timeout: 10_000 });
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
 * Holds the first user-record PATCH after registration. Reopening the
 * popup while that response is held proves the button stays hidden for
 * the whole use case, not just after a fresh repository read.
 */
async function holdUserRecordWrite(page: Page): Promise<{
  waitHeld: () => Promise<void>;
  release: () => void;
  cleanup: () => Promise<void>;
}> {
  let markHeld!: () => void;
  const seen = new Promise<void>((resolve) => {
    markHeld = resolve;
  });
  let markReleased!: () => void;
  const released = new Promise<void>((resolve) => {
    markReleased = resolve;
  });
  const handler = async (route: Route): Promise<void> => {
    if (route.request().method() !== "PATCH") {
      await route.continue();
      return;
    }
    markHeld();
    await released;
    await route.continue();
  };
  await page.route(USER_RECORD_URL, handler);
  return {
    waitHeld: () => {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const timeout = new Promise<void>((_, reject) => {
        timer = setTimeout(
          () => reject(new Error("the quick-add push was never held")),
          60_000,
        );
      });
      return Promise.race([seen, timeout]).finally(() => {
        if (timer !== undefined) {
          clearTimeout(timer);
        }
      });
    },
    release: () => markReleased(),
    cleanup: async () => {
      await page.unroute(USER_RECORD_URL, handler);
    },
  };
}

/**
 * One token through the whole chain: verify the offer, capture it,
 * click, reopen while the push is held, release it, capture `after`,
 * and prove exactly one card exists. Any broken link throws —
 * nothing here is skippable.
 */
async function attemptToken(ctx: {
  page: Page;
  sink: ShotSink;
  word: string;
}): Promise<void> {
  await expectOfferState(ctx.page, ctx.word);
  await ctx.sink.shot("token-popup-add-visible", {
    marker: "token-popup-add-word",
  });
  const forms = await candidateForms(ctx.page, ctx.word);
  // Registered BEFORE the click (a fast push would slip past otherwise);
  // the catch guard only prevents an unhandled rejection if a later
  // step throws before this promise is awaited.
  const remoteWrite = waitForUserRecordWrite(ctx.page, 600_000);
  void remoteWrite.catch(() => undefined);

  const heldPush = await holdUserRecordWrite(ctx.page);
  try {
    await ctx.page
      .getByTestId("token-popup-add-word")
      .click({ timeout: 10_000 });
    // The click must close the popup: that proves the callback ran and
    // the use case was fired (a missed click times out above instead).
    await ctx.page
      .locator(".token-popup")
      .waitFor({ state: "hidden", timeout: 10_000 });
    await heldPush.waitHeld();

    // The push response is held, so the use case cannot have settled.
    // Reopen in-page and prove `Adding` hides the action for the whole
    // in-flight window — a fresh repository read must not fill in for it.
    const reopened = await findSurfaceByText(ctx.page, ctx.word);
    if (reopened === null || !(await openToken(ctx.page, reopened, ctx.word))) {
      throw new Error("could not reopen the token while the push is held");
    }
    await ctx.page
      .locator(
        '.token-popup[data-deck-state="adding"][data-add-settled="false"]',
      )
      .waitFor({ state: "attached", timeout: 15_000 });
    expect(
      await ctx.page.getByTestId("token-popup-add-word").count(),
      "an in-flight use case must not offer the button",
    ).toBe(0);
    console.warn(
      "[shots:token-popup-add] adding popup offers no button while push is held",
    );

    heldPush.release();
    await ctx.page
      .locator(
        '.token-popup[data-add-settled="true"][data-deck-state="in-deck"]',
      )
      .waitFor({ state: "attached", timeout: 60_000 });
    expect(
      await ctx.page.getByTestId("token-popup-add-word").count(),
      "a completed use case must not offer the button in the open popup",
    ).toBe(0);
    console.warn(
      "[shots:token-popup-add] settled in-deck in the already open popup",
    );
  } finally {
    heldPush.release();
    await heldPush.cleanup().catch(() => undefined);
  }
  await capturePostCompletionFrame({
    page: ctx.page,
    sink: ctx.sink,
    word: ctx.word,
    remoteWrite,
  });
  await proveExactlyOneCard({ page: ctx.page, forms });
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
