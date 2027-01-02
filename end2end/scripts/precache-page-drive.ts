/**
 * Page driving of the storm measurement: the pre-cache marker wait,
 * home readiness, and playing the first lesson cards.
 */
import type { Page } from "@playwright/test";

export const PRECACHE_MARKER = "/__origa_card_cache_complete__";

export async function markerPresent(page: Page): Promise<boolean> {
  // The marker is stored under the absolute CDN URL (cdn_cache_url),
  // so a relative match never sees it; scan the keys like the BDD steps.
  return page.evaluate(async (marker) => {
    const cache = await caches.open("origa-cdn-v1");
    const keys = await cache.keys();
    return keys.some((request) => request.url.endsWith(marker));
  }, PRECACHE_MARKER);
}

/** Waits for the pre-cache marker; false when the budget ran out. */
export async function waitForMarker(
  page: Page,
  budgetMs: number,
): Promise<boolean> {
  const deadline = Date.now() + budgetMs;
  while (Date.now() < deadline) {
    if (await markerPresent(page).catch(() => false)) return true;
    await page.waitForTimeout(2000);
  }
  return markerPresent(page).catch(() => false);
}

export async function waitHome(page: Page): Promise<void> {
  await page
    .getByTestId("home-page")
    .waitFor({ state: "visible", timeout: 300_000 });
}

export async function openLessonAndPlay(
  page: Page,
  appBase: string,
): Promise<{ lessonAt: number; firstCardAt: number }> {
  await page.goto(`${appBase}/lesson`, { waitUntil: "domcontentloaded" });
  const lessonAt = Date.now();
  await page
    .getByTestId("lesson-content")
    .waitFor({ state: "visible", timeout: 300_000 });
  const firstCardAt = Date.now();
  await playCards(page, 5);
  return { lessonAt, firstCardAt };
}

/** Five cards: reveal, rate, or pick the first quiz option and go on. */
async function playCards(page: Page, cards: number): Promise<void> {
  for (let i = 0; i < cards; i++) {
    const reveal = page.getByTestId("lesson-show-answer-btn");
    const option = page.getByTestId("quiz-option-0");
    const good = page.getByTestId("lesson-rating-btn-good");
    const next = page.getByTestId("lesson-card-next-btn");
    const deadline = Date.now() + 20_000;
    while (Date.now() < deadline) {
      if (await reveal.isVisible().catch(() => false)) {
        await reveal.click({ timeout: 3000 }).catch(() => {});
      } else if (await good.isVisible().catch(() => false)) {
        await good.click({ timeout: 3000 }).catch(() => {});
        break;
      } else if (await option.isVisible().catch(() => false)) {
        await option.click({ timeout: 3000 }).catch(() => {});
      } else if (await next.isVisible().catch(() => false)) {
        await next.click({ timeout: 3000 }).catch(() => {});
        break;
      }
      await page.waitForTimeout(200);
    }
  }
}
