import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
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
        // Cards mount before their data resolves: the sentence slot
        // shows a skeleton until the CDN index lands, and the
        // "Загрузка словарей…" spinner until the dictionary warms up —
        // so a frame taken on a merely visible card proves a
        // placeholder, not the screen. Wait both out, then insist on
        // the rendered text.
        await expect(
          firstCard.getByTestId("examples-card-text-skeleton"),
        ).toHaveCount(0, { timeout: 30_000 });
        await expect(
          firstCard.getByTestId("translator-dict-loading"),
        ).toHaveCount(0, { timeout: 30_000 });
        await expect(firstCard.getByTestId("examples-card-text")).toBeVisible({
          timeout: 30_000,
        });
        // The cursor rests where the session setup clicked last; on a
        // loaded card that spot may sit under a hoverable control and
        // the frame would carry its tooltip (repo practice: kanji.ts).
        // Park the cursor in the corner before capturing.
        await page.mouse.move(2, 2);
        await page.waitForTimeout(100);
      },
    });
  },
};
