import { expect, type Page } from "@playwright/test";

/**
 * Opens a words-family route through the cold-boot flake.
 *
 * A cold page load boots the WASM app from scratch; while the session
 * migration is in flight the protected route shows the login screen even
 * for an authenticated user. The bootstrap persists the user locally, so
 * one reload lands on the page.
 */
export async function gotoWordsRoute(
  page: Page,
  route: string,
  readyTestId = "words-header",
): Promise<void> {
  await page.goto(route);
  try {
    await expect(page.getByTestId(readyTestId)).toBeVisible({
      timeout: 60_000,
    });
  } catch {
    await page.waitForTimeout(25_000);
    await page.reload({ waitUntil: "domcontentloaded" });
    await expect(page.getByTestId(readyTestId)).toBeVisible({
      timeout: 90_000,
    });
  }
}

/**
 * Lands on /words with a card in the list.
 *
 * The `with-word` preset leaves the page on /words after adding the card.
 * A redundant navigation boots the app again and the local seed loses the
 * LWW merge against the server snapshot, so keep the mounted page when
 * the preset already put us here. The card wait carries the cold-boot
 * reload fallback above.
 */
export async function gotoWordsWithCard(page: Page): Promise<void> {
  if (!/\/words$/.test(page.url())) await page.goto("/words");
  try {
    await expect(page.getByTestId("words-card-item").first()).toBeVisible({
      timeout: 60_000,
    });
  } catch {
    await page.waitForTimeout(25_000);
    await page.reload({ waitUntil: "domcontentloaded" });
    await expect(page.getByTestId("words-card-item").first()).toBeVisible({
      timeout: 90_000,
    });
  }
}
