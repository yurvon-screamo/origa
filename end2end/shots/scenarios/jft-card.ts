import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";

/**
 * The JFT-Basic readiness card on the home screen.
 *
 * The profile behind the screen imported the Irodori Nyuumon lessons
 * only (see the `irodori-nyuumon` preset) — that is what the readiness
 * card reads. (The sets-card JFT badge was removed in uwuwu#2648.)
 */
export const jftCardScenario: ShotScenario = {
  ...descriptors["jft-card"],
  async run({ page }, sink) {
    // The readiness card needs the CDN catalog fetch; give it a
    // generous window.
    await page
      .getByTestId("home-jft-readiness")
      .waitFor({ state: "visible", timeout: 60_000 });
    await page
      .getByTestId("home-jft-readiness-stamp")
      .waitFor({ state: "visible", timeout: 10_000 });
    await waitForSyncToastToDisappear(page);
    await sink.shot("home-jft", { marker: "home-jft-readiness-stamp" });
  },
};
