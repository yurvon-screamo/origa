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

    // Sets page: filter to Irodori so its cards fill the viewport. The
    // screen keeps its historical name; the JFT badge itself was removed
    // in uwuwu#2648, so the frame marker is the card item.
    await page.goto("/sets", { waitUntil: "domcontentloaded" });
    await page
      .getByTestId("sets-search-input")
      .waitFor({ state: "visible", timeout: 60_000 });
    await page.getByTestId("sets-search-input").fill("Irodori");
    await page
      .getByTestId("sets-loading")
      .waitFor({ state: "hidden", timeout: 60_000 });
    await page
      .getByTestId("sets-card-item")
      .first()
      .waitFor({ state: "visible", timeout: 60_000 });
    // A hovered type chip is styled like a filled one; park the cursor
    // so the frame shows the actual selection, not a transient hover.
    await page.mouse.move(2, 2);
    await page.waitForTimeout(100);
    await sink.shot("sets-jft-badge", { marker: "sets-card-item" });
  },
};
