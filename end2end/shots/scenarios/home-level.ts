import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";

/**
 * The level card on Home (uwuwu#3164): the band stamp, the three band
 * tracks and the three category rows. The profile behind the screen
 * imported the N4 corpus (the `onboarded` preset), so the tracks carry a
 * real share.
 */
export const homeLevelScenario: ShotScenario = {
  ...descriptors["home-level"],
  async run({ page }, sink) {
    await page.goto("/home");
    await page
      .getByTestId("home-page")
      .waitFor({ state: "visible", timeout: 60_000 });
    await page
      .getByTestId("home-level-progress-grammar")
      .waitFor({ state: "visible", timeout: 60_000 });
    await waitForSyncToastToDisappear(page);
    await sink.shot("home-level", { marker: "home-level-progress-words" });
  },
};
