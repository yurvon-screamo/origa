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
        await expect(
          page.getByTestId("examples-card-item").first(),
        ).toBeVisible({ timeout: 30_000 });
      },
    });
  },
};
