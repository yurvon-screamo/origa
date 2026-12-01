import { expect, type Locator, type Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotSink } from "../types.ts";

/**
 * The token popup of a phrase card with its report line.
 *
 * The phrases catalogue comes from the imported corpus, so the profile
 * behind the screen carries one (see the `onboarded` preset).
 *
 * The quick-add screens (uwuwu#1799) settle each opened popup: the hidden
 * state is found deterministically through a deck word's detail page, the
 * visible state by scanning phrase tokens for one outside the deck. Phrase
 * sentences mix in-deck and out-of-deck vocabulary, so the scan skips
 * already-settled texts instead of re-paying the deck read for each
 * repeated particle.
 */
export const tokenPopupScenario: ShotScenario = {
  ...descriptors["token-popup"],
  async run({ page }, sink) {
    await gotoSoon(page, "/phrases");
    await page
      .getByTestId("phrases-card-item")
      .first()
      .waitFor({ state: "visible", timeout: 60_000 });
    await page.waitForTimeout(3_000);
    // Token surfaces carry no data-testid; pick a verified particle so the
    // capture shows the popup state added in uwuwu#938, not a noun popup.
    const particle = /^(は|が|を|に|で|と|の|か|よ|ね|も|から|まで|へ|や)$/;
    const token = page
      .locator(".token-word .token-surface")
      .filter({ hasText: particle })
      .first();
    await token.waitFor({ state: "visible", timeout: 30_000 });
    await token.click();
    await page
      .getByTestId("token-popup-report")
      .waitFor({ state: "visible", timeout: 10_000 });
    await sink.shot("token-popup-report", { marker: "token-popup-report" });
    console.warn("[shots:token-popup] report captured");
    await closePopup(page);

    await captureVisibleAndAddedState(page, sink);
    console.warn("[shots:token-popup] hidden+visible+after captured");
  },
};

/** Navigation with a hard cap: a hanging app server must fail fast here,
 * not burn the whole test timeout in one `goto`. */
async function gotoSoon(page: Page, url: string): Promise<void> {
  try {
    await page.goto(url, { timeout: 60_000 });
  } catch {
    await page.waitForTimeout(5_000);
    await page.goto(url, { timeout: 60_000 });
  }
}

/**
 * Settles one opened popup: `visible` when the add button turns up
 * enabled, `hidden` when the button stays absent next to a visible report
 * line. A present-but-disabled button is the in-flight `Checking` row, so
 * absence only counts once the report line is up; the deadline fallback
 * is `hidden` (a slow read is not a demonstrated offer).
 */
async function popupSurface(page: Page, timeoutMs = 1_000): Promise<string> {
  // The timeout is load-bearing: with no popup open the selector never
  // resolves, and an unbounded read would hang until the test timeout.
  return (
    (await page
      .locator(".token-popup .token-popup-surface")
      .first()
      .textContent({ timeout: timeoutMs })
      .catch(() => null)) ?? ""
  ).trim();
}

/**
 * Opens exactly this token's popup: clicks, waits for the popup, and
 * verifies it shows this token (a covering popup swallows clicks, so a
 * mismatch means stale — close and retry once). Returns false when the
 * token never gets its own popup.
 */
async function openToken(
  page: Page,
  surface: Locator,
  text: string,
): Promise<boolean> {
  for (let attempt = 0; attempt < 2; attempt++) {
    if (attempt > 0 || (await popupSurface(page)) !== text) {
      await surface
        .scrollIntoViewIfNeeded({ timeout: 3_000 })
        .catch(() => undefined);
      await surface.click({ timeout: 3_000 }).catch(() => undefined);
    }
    await page
      .locator(".token-popup")
      .waitFor({ state: "visible", timeout: 4_000 })
      .catch(() => undefined);
    if ((await popupSurface(page)) === text) {
      return true;
    }
    await closePopup(page);
  }
  return false;
}

async function closePopup(page: Page): Promise<void> {
  await page.keyboard.press("Escape").catch(() => undefined);
  await page
    .locator(".token-popup")
    .waitFor({ state: "hidden", timeout: 4_000 })
    .catch(() => undefined);
}

async function settlePopup(page: Page): Promise<"hidden" | "visible"> {
  await page
    .locator(".token-popup")
    .waitFor({ state: "visible", timeout: 8_000 });
  const addButton = page.getByTestId("token-popup-add-word");
  const report = page.getByTestId("token-popup-report");
  await expect(report, "popup settled").toBeVisible({ timeout: 8_000 });
  const deadline = Date.now() + 10_000;
  let absentStreak = 0;
  for (;;) {
    if (await addButton.isVisible().catch(() => false)) {
      if (await addButton.isEnabled().catch(() => false)) {
        return "visible";
      }
      absentStreak = 0;
    } else {
      absentStreak++;
      if (absentStreak >= 5) {
        return "hidden";
      }
    }
    if (Date.now() > deadline) {
      return "hidden";
    }
    await page.waitForTimeout(200);
  }
}

/**
 * Clicks through token surfaces until `wanted` settles, then returns it.
 * Texts that already settled otherwise are skipped: the same particle
 * repeats across sentences with the same verdict. Scrolls for more cards
 * when the rendered ones are exhausted.
 */
async function findToken(
  page: Page,
  wanted: "hidden" | "visible",
  budget = 120,
  timeoutMs = 300_000,
): Promise<Locator> {
  const settled = new Map<string, "hidden" | "visible">();
  const deadline = Date.now() + timeoutMs;
  let clicks = 0;
  let nulls = 0;
  for (
    let round = 0;
    round < 6 && clicks < budget && Date.now() < deadline;
    round++
  ) {
    const surfaces = page.locator(".token-word .token-surface");
    const count = await surfaces.count();
    for (
      let index = 0;
      index < count && clicks < budget && Date.now() < deadline;
      index++
    ) {
      const surface = surfaces.nth(index);
      const text = (
        (await surface.textContent({ timeout: 3_000 }).catch(() => null)) ?? ""
      ).trim();
      if (text === "") {
        continue;
      }
      const prior = settled.get(text);
      if (prior !== undefined && prior !== wanted) {
        continue;
      }
      clicks++;
      const t0 = Date.now();
      const opened = await openToken(page, surface, text);
      const t1 = Date.now();
      const verdict = opened ? await settlePopup(page).catch(() => null) : null;
      const t2 = Date.now();
      await closePopup(page);
      if (clicks <= 3 || clicks % 10 === 0) {
        console.warn(
          `[shots:token-popup] open#${clicks} text=${text} opened=${opened} verdict=${verdict} openMs=${t1 - t0} settleMs=${t2 - t1}`,
        );
      }
      if (verdict === null) {
        nulls++;
        continue;
      }
      if (text !== "") {
        settled.set(text, verdict);
      }
      if (verdict === wanted) {
        // Reopen for the caller: it captures against the open popup.
        if (await openToken(page, surface, text)) {
          return surface;
        }
      }
    }
    await surfaces
      .nth(Math.max(count - 1, 0))
      .scrollIntoViewIfNeeded({ timeout: 3_000 })
      .catch(() => undefined);
    await page.waitForTimeout(1_500);
    if (clicks % 20 === 0 || round === 5) {
      const tally = [...settled.values()].reduce(
        (acc, v) => ({ ...acc, [v]: (acc[v] ?? 0) + 1 }),
        {} as Record<string, number>,
      );
      console.warn(
        `[shots:token-popup] findToken(${wanted}) round ${round}: clicks=${clicks} nulls=${nulls} tally=${JSON.stringify(tally)}`,
      );
    }
  }
  throw new Error(
    `no token settled as ${wanted} after ${clicks} opens (${nulls} nulls)`,
  );
}

/**
 * The add button is gone for a word already in the deck (uwuwu#1799).
 * Settled on the candidate detail page (static after load, unlike the
 * backfilling phrases list): pedagogically simple sentences settle hidden
 * within a few opens.
 */
async function captureHiddenState(page: Page, sink: ShotSink): Promise<void> {
  await findToken(page, "hidden", 12, 120_000);
  await sink.shot("token-popup-add-hidden", {
    marker: "token-popup-report",
  });
  await closePopup(page);
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * The add button is offered for a word outside the deck; clicking it and
 * reopening the same token shows the deck state without a reload. The
 * visible→click→hidden chain with a fresh repository read on every step
 * IS the proof: `visible` means the deck lacked the target, `hidden` on
 * reopen means the click wrote it — no second card can be created because
 * the button is gone. (Do not key detail-page checks on the surface text:
 * the stored card keeps the dictionary base form, which may differ from
 * the surface, e.g. kana あいかわらず vs stored 相変わらず.)
 */
async function captureVisibleAndAddedState(
  page: Page,
  sink: ShotSink,
): Promise<void> {
  // A word above the onboarded N4 deck with dictionary examples: its
  // own sentences use unconstrained vocabulary, so an out-of-deck token
  // is the norm rather than luck. Falls back to a second candidate.
  const candidates = ["あいかわらず", "曖昧"];
  let surface: Locator | null = null;
  let word = "";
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
    const tokenCount = await page.locator(".token-word .token-surface").count();
    const diag = await page.evaluate(() => ({
      overlays: document.querySelectorAll(
        '[data-testid="app-loading-overlay"],[data-testid="loading-overlay"]',
      ).length,
      popups: document.querySelectorAll(".token-popup").length,
      wordTokens: document.querySelectorAll(".token-word").length,
      plainTokens: document.querySelectorAll(".token-plain").length,
      firstBox: (() => {
        const el = document.querySelector(".token-word .token-surface");
        if (!el) return null;
        const r = el.getBoundingClientRect();
        const at = document.elementFromPoint(
          r.x + r.width / 2,
          r.y + r.height / 2,
        );
        return {
          x: Math.round(r.x),
          y: Math.round(r.y),
          w: Math.round(r.width),
          h: Math.round(r.height),
          hit: at
            ? `${at.tagName}.${(at as Element).className}`.slice(0, 80)
            : null,
        };
      })(),
    }));
    console.warn(
      `[shots:token-popup] candidate ${candidate}: tokens=${tokenCount} diag=${JSON.stringify(diag)}`,
    );
    if (tokenCount === 0) {
      continue;
    }
    await page.waitForTimeout(3_000);
    try {
      await captureHiddenState(page, sink);
      console.warn("[shots:token-popup] hidden captured");
      surface = await findToken(page, "visible", 60, 300_000);
    } catch {
      continue;
    }
    word = (await surface!.textContent())?.trim() ?? "";
    if (word === "") {
      surface = null;
      continue;
    }
    break;
  }
  if (surface === null || word === "") {
    throw new Error("no out-of-deck token on the candidate detail pages");
  }
  await sink.shot("token-popup-add-visible", {
    marker: "token-popup-add-word",
  });

  // The token is still offered: the click below is the creation itself.
  // The detail page stays open on the candidate, so the token is found
  // by its exact text.
  const surfaceAgain = page
    .locator(".token-word .token-surface")
    .filter({ hasText: new RegExp(`^${escapeRegExp(word)}$`) })
    .first();
  await surfaceAgain
    .scrollIntoViewIfNeeded({ timeout: 3_000 })
    .catch(() => undefined);
  expect(await openToken(page, surfaceAgain, word), "reopened the token").toBe(
    true,
  );
  await expect(
    page.getByTestId("token-popup-add-word"),
    "the offer is still up",
  ).toBeVisible({ timeout: 15_000 });
  await page.getByTestId("token-popup-add-word").click();
  // The click closes the popup and fires the creation flow; the deck
  // read after it settles on the written card. The write lands
  // asynchronously, so reopen until the fresh read sees it.
  let verdict: "hidden" | "visible" | null;
  const landed = Date.now() + 30_000;
  for (;;) {
    await openToken(page, surfaceAgain, word).catch(() => false);
    verdict = await settlePopup(page).catch(() => null);
    await closePopup(page);
    if (verdict === "hidden" || Date.now() > landed) {
      break;
    }
    await page.waitForTimeout(2_000);
  }
  expect(verdict, "the added word hides quick-add on reopen").toBe("hidden");
  expect(await openToken(page, surfaceAgain, word), "capture popup").toBe(true);
  await sink.shot("token-popup-add-after", { marker: "token-popup-report" });
}
