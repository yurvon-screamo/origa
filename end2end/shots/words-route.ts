import type { Page } from "@playwright/test";

import { waitForColdBoot, waitForFontsReady } from "../helpers/wait.ts";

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
  await waitForColdBoot(page, page.getByTestId(readyTestId).first(), {
    label: `words route ${readyTestId}`,
  });
}

/**
 * Lands on /words with a card in the list.
 *
 * The `with-word` preset leaves the page on /words after adding the card.
 * A redundant navigation boots the app again and the local seed loses the
 * LWW merge against the server snapshot, so keep the mounted page when
 * the preset already put us here.
 */
export async function gotoWordsWithCard(page: Page): Promise<void> {
  if (!/\/words$/.test(page.url())) await page.goto("/words");
  // A visible first card proves the list is non-empty: no card, no proof.
  await waitForColdBoot(page, page.getByTestId("words-card-item").first(), {
    label: "words-card-item",
  });
  await waitForFontsReady(page);
}
