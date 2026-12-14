import { waitForColdBoot, waitForFontsReady } from "../../helpers/wait.ts";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The grammar list page — the rule cards grid.
 *
 * The preset seeds two grammar cards (the acquaintance hand), enough to
 * show the card pattern: one border per card, the rule rendered as card
 * content (task 20261109231401).
 */
export const grammarPageScenario: ShotScenario = {
  ...descriptors["grammar-page"],
  async run({ page }, sink) {
    await page.goto("/grammar");
    await waitForColdBoot(page, page.getByTestId("grammar-card-item").first(), {
      label: "grammar-card-item",
    });
    await waitForFontsReady(page);
    await sink.shot("grid-full", { fullPage: true, marker: "grammar-page" });
    await sink.shot("grid-viewport", { marker: "grammar-page" });
  },
};
