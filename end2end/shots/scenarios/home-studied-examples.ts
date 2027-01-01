import { expect } from "@playwright/test";

import { STUDIED_EXAMPLE_CARDS } from "../presets/studied-today-examples.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAppReady, waitForSyncToastToDisappear } from "./simple-page.ts";

/** Sentence translations the seeded cards must show as their meaning. */
export const STUDIED_EXAMPLE_MEANINGS: Record<string, string> = {
  深い: "Это озеро очень глубокое.",
  間違い: "Это распространенная ошибка.",
  首相: "Премьер-министр выйдет в эфир завтра.",
};

/**
 * «Изучали сегодня» with example cards (uwuwu#3488): the meaning line
 * is the translation of the example sentence, never the word itself.
 *
 * The cards mount before their chunks land: the frame waits for the
 * translations themselves, not for the card count.
 */
export const homeStudiedExamplesScenario: ShotScenario = {
  ...descriptors["home-studied-examples"],
  async run({ page }, sink) {
    await page.goto("/home");
    const list = page.getByTestId("home-recent-study");
    await expect(list).toBeVisible({ timeout: 60_000 });
    await waitForAppReady(page);
    for (const { word } of STUDIED_EXAMPLE_CARDS) {
      await expect(list).toContainText(STUDIED_EXAMPLE_MEANINGS[word], {
        timeout: 30_000,
      });
      await expect(list).not.toContainText(`${word}${word}`);
    }
    await waitForSyncToastToDisappear(page);
    await list.scrollIntoViewIfNeeded();
    await page.mouse.move(2, 2);
    await sink.shot("studied-examples", { marker: "home-recent-study" });
  },
};
