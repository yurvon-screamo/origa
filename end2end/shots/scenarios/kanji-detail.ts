import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { waitForAppReady } from "./simple-page.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The kanji detail page (uwuwu #3447: sensor writing practice removed;
 * the stroke-order reference stays). The capture lands directly on the
 * seeded kanji card's detail (acquaintance-hand preset).
 */
export const kanjiDetailScenario: ShotScenario = {
  ...descriptors["kanji-detail"],
  async run({ page, viewport }, sink) {
    await page.goto("/kanji/01JCAV0KQVYD4F5H8P0EQ5Z792", {
      waitUntil: "domcontentloaded",
    });
    const detail = page.getByTestId("kanji-detail");
    await expect(detail).toBeVisible({ timeout: 120_000 });
    await waitForAppReady(page);
    await page.mouse.move(2, 2);
    await page.waitForTimeout(300);
    await sink.shot("kanji-detail", { marker: "kanji-detail" });
    void viewport;
  },
};
