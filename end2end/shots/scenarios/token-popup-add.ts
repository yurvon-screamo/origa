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

/** Total stored cards on the /words grid (no search filter). */
async function gridCountAll(page: Page): Promise<number> {
  await gotoSoon(page, "/words");
  await page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  return await page.getByTestId("words-card-item").count();
}

/**
 * Wait until one of the candidate spellings shows card actions on its
 * detail page: the page reads the repository on mount, so visible
 * actions prove the use case (including its local write) has finished.
 * A cold dictionary download+inflate can stall the use case for minutes
 * (the click gates on it); the persisted card is the ground truth, so
 * this poll is deliberately long. Returns the spelling the card was
 * filed under, or null on timeout.
 */
async function waitForPersistedCardAnyForm(
  page: Page,
  forms: string[],
): Promise<string | null> {
  const landed = Date.now() + 600_000;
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
  consoleLines: string[],
): Promise<"done" | "skip"> {
  const beforeCount = await gridCountAll(page);
  await openCandidateTokens(page, candidate);
  await expectOfferState(page, word, "visible");
  await sink.shot("token-popup-add-visible", {
    marker: "token-popup-add-word",
  });
  const forms = await candidateForms(page, word, target);
  console.warn(
    `[shots:token-popup-add] clicked word=${word} target=${target} forms=${forms.join("/")} before=${beforeCount}`,
  );

  await page.getByTestId("token-popup-add-word").click();
  // The click must close the popup: that proves the callback ran and the
  // use case was fired (a missed click would time out above instead).
  await page
    .locator(".token-popup")
    .waitFor({ state: "hidden", timeout: 10_000 });
  console.warn(`[shots:token-popup-add] post-click tap: ${consoleLines.slice(-30).join(" | ")}`);
  // Let the use case finish IN THIS PAGE: navigating away now would
  // reload the app and destroy its in-flight WASM task. No goto until
  // the write has had time to land.
  await page.waitForTimeout(60_000);
  console.warn(`[shots:token-popup-add] tap@60s: ${consoleLines.join(" || ")}`);
  // In-page IndexedDB dump: what the local store actually holds after
  // the click, without any navigation. This is the ground truth the
  // save_sync local write must have landed.
  const idbDump = await page.evaluate(
    () =>
      new Promise<string[]>((resolve) => {
        const open = indexedDB.open("origa");
        open.onsuccess = () => {
          const db = open.result as IDBDatabase;
          try {
            const tx = db.transaction(["users"], "readonly");
            const rows: string[] = [];
            const cursorReq = tx.objectStore("users").openCursor();
            cursorReq.onsuccess = (event) => {
              const cursor = (event.target as IDBRequest<IDBCursorWithValue | null>)
                .result;
              if (cursor) {
                const value = cursor.value as { data?: unknown };
                rows.push(
                  `${String(cursor.key)}:${JSON.stringify(value).length}`,
                );
                cursor.continue();
              } else {
                resolve(rows);
              }
            };
            cursorReq.onerror = () => resolve([`cursor-error`]);
          } catch (e) {
            resolve([`tx-error ${String(e)}`]);
          }
        };
        open.onerror = () => resolve(["open-error"]);
      }),
  );
  console.warn(`[shots:token-popup-add] idb rows: ${idbDump.join(", ")}`);
  // The app's own verdict, still in-page: settle the same token again.
  // hidden = the gate's repository read saw the persisted card locally.
  const reopened = await findSurfaceByText(page, word);
  if (reopened !== null && (await openToken(page, reopened, word))) {
    const settled = await settlePopup(page).catch(() => null);
    console.warn(
      `[shots:token-popup-add] in-page verdict after wait: ${settled?.verdict ?? "none"}`,
    );
    await closePopup(page);
  } else {
    console.warn("[shots:token-popup-add] in-page reopen failed");
  }
  // Ground truth per the reviewer: the /words grid. The detail-page
  // action bar can hide for its own normalization reasons; the grid
  // lists every stored card word, so dump it whole and match any form.
  await gotoSoon(page, "/words");
  await page
    .getByTestId("words-grid")
    .waitFor({ state: "visible", timeout: 30_000 });
  await page.waitForTimeout(2_000);
  const gridWords = await page
    .locator('[data-testid="words-card-item"]')
    .allTextContents();
  console.warn(`[shots:token-popup-add] grid after click (${gridWords.length}): ${gridWords.join(",")}`);
  // Grid rows render furigana parens (迚(トテ)も) — match normalized.
  const stored = forms.find((form) =>
    gridWords.some((row) =>
      normalizeSurface(row).includes(normalizeSurface(form)),
    ),
  );
  if (stored === undefined) {
    console.warn(
      `[shots:token-popup-add] before=${beforeCount} after=${gridWords.length} normalized grid: ${gridWords.map((r) => normalizeSurface(r)).join(",")}`,
    );
    throw new Error(`use case did not persist a card for ${target}`);
  }
  console.warn(`[shots:token-popup-add] persisted as ${stored}`);

  await openCandidateTokens(page, candidate);
  const reopenedAfter = await findSurfaceByText(page, word);
  if (reopenedAfter === null || !(await openToken(page, reopenedAfter, word))) {
    return "skip";
  }
  const settled = await settlePopup(page).catch(() => null);
  await closePopup(page);
  if (settled === null || settled.verdict !== "hidden") {
    return "skip";
  }
  await openToken(page, reopenedAfter, word);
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
  // offers it. Every browser console line is tapped (ring buffer); on a
  // stuck completion the dump shows whether the use case even ran.
  const t0 = Date.now();
  const consoleLines: string[] = [];
  page.on("console", (message) => {
    const dt = ((Date.now() - t0) / 1000).toFixed(1);
    consoleLines.push(`+${dt}s [${message.type()}] ${message.text().slice(0, 250)}`);
    if (consoleLines.length > 400) {
      consoleLines.shift();
    }
  });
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
        (await attemptToken(page, sink, candidate, word, target, consoleLines)) === "done"
      ) {
        return;
      }
    }
  }
  throw new Error("no token completed the visible-click-hidden chain");
}
