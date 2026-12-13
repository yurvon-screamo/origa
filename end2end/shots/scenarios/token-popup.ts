import type { Locator, Page } from "@playwright/test";

import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotContext } from "../types.ts";
import type { ShotSink } from "../types.ts";

/**
 * The token popup of a phrase card with its report line.
 *
 * The phrases catalogue comes from the imported corpus, so the profile
 * behind the screen carries one (see the `onboarded` preset).
 */
export const tokenPopupScenario: ShotScenario = {
  ...descriptors["token-popup"],
  async run({ page }: ShotContext, sink: ShotSink) {
    await gotoSoon(page, "/phrases");
    await page
      .getByTestId("phrases-card-item")
      .first()
      .waitFor({ state: "visible", timeout: 60_000 });
    // The token visibility wait below is the gate for tokenization — no
    // fixed pause before it: on a slow device 3 s was still too short.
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
    // The old 3 s pause also covered webfonts; wait for the real state.
    await waitForFontsReady(page);
    await sink.shot("token-popup-report", { marker: "token-popup-report" });
    console.warn("[shots:token-popup] report captured");
    await closePopup(page);
  },
};

/** Navigation with a hard cap: a hanging app server must fail fast here,
 * not burn the whole test timeout in one `goto`. */
export async function gotoSoon(page: Page, url: string): Promise<void> {
  try {
    await page.goto(url, { timeout: 60_000 });
  } catch {
    // Retry immediately: each `goto` already waits for a navigated state up
    // to its own ceiling, so a blind pause between attempts only adds time.
    await page.goto(url, { timeout: 60_000 });
  }
}

/** Surface text without the furigana reading: a kanji token reads
 * «彼(かれ)» via `<rp>` brackets while the popup surface is bare «彼». */
export function normalizeSurface(text: string): string {
  return text.replace(/\(.*?\)/g, "").trim();
}

export async function popupSurface(
  page: Page,
  timeoutMs = 1_000,
): Promise<string> {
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
 * token never gets its own popup. Texts are compared normalized: kanji
 * token surfaces carry their reading in parentheses.
 */
export async function openToken(
  page: Page,
  surface: Locator,
  text: string,
): Promise<boolean> {
  const want = normalizeSurface(text);
  for (let attempt = 0; attempt < 2; attempt++) {
    if (attempt > 0 || normalizeSurface(await popupSurface(page)) !== want) {
      await surface
        .scrollIntoViewIfNeeded({ timeout: 3_000 })
        .catch(() => undefined);
      await surface.click({ timeout: 3_000 }).catch(() => undefined);
    }
    await page
      .locator(".token-popup")
      .waitFor({ state: "visible", timeout: 4_000 })
      .catch(() => undefined);
    if (normalizeSurface(await popupSurface(page)) !== want) {
      await closePopup(page);
      continue;
    }
    // Viewport matters: visibility checks below are viewport-sensitive,
    // and a popup under the fold would read as absent.
    await page
      .locator(".token-popup")
      .scrollIntoViewIfNeeded({ timeout: 3_000 })
      .catch(() => undefined);
    if (normalizeSurface(await popupSurface(page)) === want) {
      return true;
    }
    await closePopup(page);
  }
  return false;
}

export async function closePopup(page: Page): Promise<void> {
  await page.keyboard.press("Escape").catch(() => undefined);
  await page
    .locator(".token-popup")
    .waitFor({ state: "hidden", timeout: 4_000 })
    .catch(() => undefined);
}

export type Settlement = {
  verdict: "hidden" | "visible";
  /** The disabled `Checking` row was observed before the verdict. */
  checkingSeen: boolean;
};

/**
 * Settles one opened popup on DOM presence, never viewport visibility.
 * The Checking row always keeps a disabled button in the DOM, so
 * sustained button absence with a rendered report means resolved InDeck —
 * never a still-reading popup. Without a rendered report the popup is
 * unusable and the result is inconclusive (`null`), never `hidden`.
 */
export async function settlePopup(page: Page): Promise<Settlement | null> {
  const popup = page.locator(".token-popup");
  if ((await popup.count().catch(() => 0)) === 0) {
    await popup
      .first()
      .waitFor({ state: "attached", timeout: 8_000 })
      .catch(() => null);
    if ((await popup.count().catch(() => 0)) === 0) {
      return null;
    }
  }
  // No scrolling here: openToken already brought the popup into view,
  // and every millisecond counts for observing the Checking row before
  // the deck read resolves.
  const addButton = page.getByTestId("token-popup-add-word");
  const report = page.getByTestId("token-popup-report");
  let checkingSeen = false;
  // First sighting, before any waits: the popup just attached, so the
  // read cannot have resolved yet — a present-disabled button here is
  // the Checking row mid-flight, not a race with the verdict below.
  try {
    if (
      (await addButton.count()) > 0 &&
      !(await addButton.first().isEnabled())
    ) {
      checkingSeen = true;
    }
  } catch {
    // Fall through to the polling loop below.
  }
  let absentStreak = 0;
  const deadline = Date.now() + 15_000;
  for (;;) {
    if ((await addButton.count().catch(() => 0)) > 0) {
      if (
        await addButton
          .first()
          .isEnabled()
          .catch(() => false)
      ) {
        return { verdict: "visible", checkingSeen };
      }
      checkingSeen = true;
      absentStreak = 0;
    } else if ((await report.count().catch(() => 0)) > 0) {
      absentStreak++;
      if (absentStreak >= 5) {
        return { verdict: "hidden", checkingSeen };
      }
    } else {
      absentStreak = 0;
    }
    if (Date.now() > deadline) {
      return null;
    }
    // Poll interval of the bounded state loop, not a settle sleep: the
    // loop exits on an observed verdict, the deadline only bounds a hang.
    await page.waitForTimeout(100);
  }
}
