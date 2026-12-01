import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { gotoWordsWithCard } from "../words-route.ts";

/**
 * The words screen — the vocabulary card grid.
 *
 * The preset seeds exactly one word, enough to show the card pattern:
 * one border per card, the word rendered as card content (task
 * 20261111125434).
 */
export const wordsGridScenario: ShotScenario = {
  ...descriptors["words-grid"],
  async run({ page }, sink) {
    await gotoWordsWithCard(page);
    await page.waitForTimeout(2_000); // fonts settle
    await sink.shot("grid-full", {
      fullPage: true,
      marker: "words-card-item",
    });
    await sink.shot("grid-viewport", { marker: "words-card-item" });
  },
};
