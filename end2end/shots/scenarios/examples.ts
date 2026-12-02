import { expect } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureSimplePage } from "./simple-page.ts";

/**
 * The examples list of a profile with example cards.
 *
 * The `due-examples` preset seeds three example SRS cards, so the list
 * renders card items — the screen documents the populated list (the
 * empty state is a fresh profile's concern, not this screen's proof).
 */
export const examplesScenario: ShotScenario = {
  ...descriptors["examples"],
  async run({ page }, sink) {
    await captureSimplePage(page, sink, {
      route: "/examples",
      marker: "examples-page",
      screen: "examples-list",
      beforeShot: async () => {
        // The screen documents the populated list: no card, no proof.
        const firstCard = page.getByTestId("examples-card-item").first();
        await expect(firstCard).toBeVisible({ timeout: 30_000 });
        // Cards mount before the dictionary data resolves: the sentence
        // slot shows the "Загрузка словарей…" spinner meanwhile, so a
        // frame taken on a merely visible card proves the placeholder,
        // not the screen. Wait out the warmup, then insist on the text.
        await expect(
          firstCard.getByTestId("translator-dict-loading"),
        ).toHaveCount(0, { timeout: 30_000 });
        await expect(firstCard.getByTestId("examples-card-text")).toBeVisible({
          timeout: 30_000,
        });
      },
    });
  },
};
