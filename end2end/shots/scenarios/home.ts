import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAppReady, waitForSyncToastToDisappear } from "./simple-page.ts";

/**
 * The home screen with an empty corpus.
 *
 * The first screen a user sees — the one every pull request that touches
 * the layout has to show.
 */
export const homeScenario: ShotScenario = {
  ...descriptors.home,
  async run({ page }, sink) {
    await page.goto("/home");
    await page
      .getByTestId("home-page")
      .waitFor({ state: "visible", timeout: 60_000 });
    await waitForAppReady(page);
    await waitForSyncToastToDisappear(page);
    await sink.shot("home", { marker: "home-page" });
  },
};
