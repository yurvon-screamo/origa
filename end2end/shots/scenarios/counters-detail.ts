import { expect } from "@playwright/test";

import { waitForColdBoot, waitForFontsReady } from "../../helpers/wait.ts";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The counters detail page — readings table and the examples section.
 *
 * The preset seeds one counter card (本, the counter-due preset); the
 * detail shows the hero, the readings table and the examples card as
 * top-level sections — one border per card (task 20261109231401).
 */
export const countersDetailScenario: ShotScenario = {
  ...descriptors["counters-detail"],
  async run({ page }, sink) {
    await page.goto("/counters");
    const card = page
      .locator('[data-testid="counter-card-item"]', { hasText: "本" })
      .first();
    await waitForColdBoot(page, card, { label: "counter 本 card" });
    await card.click();
    await expect(page.getByTestId("counters-detail-hero")).toBeVisible({
      timeout: 30_000,
    });
    // The examples card renders only for suffixes with dictionary
    // words; 本 has plenty — its presence is part of the screen.
    await expect(page.getByTestId("counters-detail-examples")).toBeVisible({
      timeout: 30_000,
    });
    await waitForFontsReady(page);
    await sink.shot("detail-full", {
      fullPage: true,
      marker: "counters-detail-examples",
    });
    await sink.shot("detail-viewport", {
      marker: "counters-detail-hero",
    });
  },
};
