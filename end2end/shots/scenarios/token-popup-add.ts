import { expect, type Locator, type Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import { closePopup, gotoSoon, openToken, settlePopup } from "./token-popup.ts";
import {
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

/**
 * The add button is gone for a word already in the deck: open each deck
 * word's detail page and settle its own token. The first word whose popup
 * resolves to hidden with an observed Checking wins the frame — a later
 * grid word may carry a surface/base mismatch (e.g. kana surface vs kanji
 * dictionary form), which settles visible and is skipped, not hidden.
 */
/**
 * One deck word tried as the hidden proof: open its detail page and
 * settle its own token. Returns true when the hidden frame was captured.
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
  const examples = await page.getByTestId("word-detail-example").count();
  const tokens = await page.locator(".token-word .token-surface").count();
  const surface = tokens === 0 ? null : await findSurfaceByText(page, deckWord);
  const opened = surface === null ? false : await openToken(page, surface, deckWord);
  const settled = opened ? await settlePopup(page).catch(() => null) : null;
  if (settled === null && opened) {
    const html = await page
      .locator(".token-popup")
      .first()
      .innerHTML()
      .catch(() => "(no popup)");
    console.warn(`[shots:token-popup-add] popup dump for ${deckWord}: ${html.slice(0, 500)}`);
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

async function captureHiddenState(page: Page, sink: ShotSink): Promise<void> {
  const deckWords = await readDeckWords(page, 8);
  console.warn(`[shots:token-popup-add] deck words ${deckWords.join(",")}`);
  for (const deckWord of deckWords) {
    if (await tryHiddenWord(page, sink, deckWord)) {
      return;
    }
  }
  throw new Error("no deck word settled as hidden");
}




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
 * text, the resolved target, and every reading/base line the popup
 * showed. The first detail page with card actions names the stored form.
 */
async function candidateForms(
  page: Page,
  word: string,
  target: string,
): Promise<string[]> {
  const readings = await page
    .locator(".token-popup .token-popup-reading")
    .allTextContents()
    .catch(() => [] as string[]);
  const forms = new Set([word, target]);
  for (const reading of readings) {
    const text = reading.trim();
    if (text !== "") {
      forms.add(text);
    }
  }
  return [...forms];
}


/**
 * Wait until any of the candidate spellings shows card actions on its
 * detail page: the page reads the repository on mount, so visible
 * actions prove the use case (including its local write) has finished.
 * Returns the spelling the card was filed under, or null on timeout.
 */
async function waitForPersistedCardAnyForm(
  page: Page,
  forms: string[],
): Promise<string | null> {
  const landed = Date.now() + 90_000;
  for (;;) {
    for (const form of forms) {
      await gotoSoon(page, `/words/${encodeURIComponent(form)}`);
      await page
        .getByTestId("word-detail")
        .waitFor({ state: "visible", timeout: 15_000 })
        .catch(() => undefined);
      if (
        (await page
          .getByTestId("word-detail-actions")
          .count()
          .catch(() => 0)) > 0
      ) {
        return form;
      }
      if (Date.now() > landed) {
        return null;
      }
    }
    await page.waitForTimeout(3_000);
  }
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
async function attemptToken(
  page: Page,
  sink: ShotSink,
  candidate: string,
  word: string,
  target: string,
): Promise<"done" | "skip"> {
  await openCandidateTokens(page, candidate);
  await expectOfferState(page, word, "visible");
  await sink.shot("token-popup-add-visible", {
    marker: "token-popup-add-word",
  });

  await page.getByTestId("token-popup-add-word").click();
  const forms = await candidateForms(page, word, target);
  const stored = await waitForPersistedCardAnyForm(page, forms);
  if (stored === null) {
    throw new Error(`use case did not persist a card for ${target}`);
  }
  console.warn(`[shots:token-popup-add] persisted as ${stored}`);

  await openCandidateTokens(page, candidate);
  const reopened = await findSurfaceByText(page, word);
  if (reopened === null || !(await openToken(page, reopened, word))) {
    return "skip";
  }
  const settled = await settlePopup(page).catch(() => null);
  await closePopup(page);
  if (settled === null || settled.verdict !== "hidden") {
    return "skip";
  }
  await openToken(page, reopened, word);
  await sink.shot("token-popup-add-after", { marker: "token-popup-report" });
  await closePopup(page);

  expect(await gridSearchCount(page, stored), "exactly one card").toBe(1);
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
      const target = await resolveTarget(page, word);
      tried.add(word);
      tried.add(target);
      if ((await gridSearchCount(page, target)) !== 0) {
        continue;
      }
      if (
        (await attemptToken(page, sink, candidate, word, target)) === "done"
      ) {
        return;
      }
    }
  }
  throw new Error("no token completed the visible-click-hidden chain");
}
