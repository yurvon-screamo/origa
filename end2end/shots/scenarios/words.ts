import { expect } from "@playwright/test";

import { gotoWordsRoute } from "../words-route.ts";
import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The words screen (vocabulary list) with a card in it.
 *
 * The header of this screen (title + tab strip + add button) is the
 * narrow-viewport regression surface: the capture pair proves the title
 * and the tabs stay a deliberate grid (title row, full-width tab strip)
 * instead of an accidental wrap. The `with-word` preset seeds one card,
 * so the pair also proves the filled list — the empty state is the
 * `lists-empty` scenario's screen.
 */
export const wordsScenario: ShotScenario = {
  ...descriptors.words,
  async run({ page }, sink) {
    // The `with-word` preset leaves the page on /words after adding the
    // card. A redundant navigation boots the app again and the local
    // seed loses the LWW merge against the server snapshot, so keep the
    // mounted page when the preset already put us here.
    if (!/\/words$/.test(page.url())) await gotoWordsRoute(page, "/words");
    try {
      await expect(page.getByTestId("words-card-item").first()).toBeVisible({
        timeout: 60_000,
      });
    } catch {
      // A cold page load boots the WASM app from scratch; while the
      // session migration is in flight the protected route shows the
      // login screen even for an authenticated user. The bootstrap
      // persists the user locally, so one reload lands on the page.
      await page.waitForTimeout(25_000);
      await page.reload({ waitUntil: "domcontentloaded" });
      await expect(page.getByTestId("words-card-item").first()).toBeVisible({
        timeout: 90_000,
      });
    }
    // The screen documents the filled list: no card, no proof.
    await expect(page.getByTestId("words-card-item")).not.toHaveCount(0);
    await page.waitForTimeout(2_000); // fonts settle
    await sink.shot("words", { marker: "words-page" });
    await sink.shot("words-full", { fullPage: true, marker: "words-page" });
  },
};
