import type { Locator, Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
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
  },
};

/** Navigation with a hard cap: a hanging app server must fail fast here,
 * not burn the whole test timeout in one `goto`. */
export async function gotoSoon(page: Page, url: string): Promise<void> {
  try {
    await page.goto(url, { timeout: 60_000 });
  } catch {
    await page.waitForTimeout(5_000);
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
 * Settles one opened popup. `hidden` requires the `Checking` row to have
 * been observed first: sustained absence alone cannot tell "in deck" from
 * "read still in flight", so without a witnessed resolution the result is
 * inconclusive (`null`), never `hidden`.
 */
export async function settlePopup(page: Page): Promise<Settlement | null> {
  await page
    .locator(".token-popup")
    .waitFor({ state: "visible", timeout: 8_000 })
    .catch(() => null);
  const addButton = page.getByTestId("token-popup-add-word");
  const report = page.getByTestId("token-popup-report");
  if (!(await report.isVisible({ timeout: 8_000 }).catch(() => false))) {
    return null;
  }
  let checkingSeen = false;
  const deadline = Date.now() + 10_000;
  for (;;) {
    const visible = await addButton.isVisible().catch(() => false);
    if (visible) {
      if (await addButton.isEnabled().catch(() => false)) {
        return { verdict: "visible", checkingSeen };
      }
      checkingSeen = true;
    } else if (checkingSeen) {
      return { verdict: "hidden", checkingSeen };
    }
    if (Date.now() > deadline) {
      return null;
    }
    await page.waitForTimeout(100);
  }
}
