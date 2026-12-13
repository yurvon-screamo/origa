import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";

/** First-run consent: logged in, with the pre-approval script withheld. */
export const consentScenario: ShotScenario = {
  ...descriptors["consent"],
  async run({ page }, sink) {
    await expect(
      page.getByTestId("resource-consent-download-button"),
    ).toBeVisible({ timeout: 60_000 });
    // The consent screen mounts while the boot splash is fading and
    // then fades in itself. Wait for both to settle: a frame taken
    // mid-progress is not a stable baseline.
    await page
      .locator("#origa-boot-splash")
      .waitFor({ state: "detached", timeout: 60_000 });
    await page.waitForFunction(
      () => {
        const overlay = document.querySelector(
          ".loading-overlay.anima-page-fade",
        );
        return overlay !== null && getComputedStyle(overlay).opacity === "1";
      },
      null,
      { timeout: 60_000 },
    );
    await sink.shot("consent-screen", {
      marker: "resource-consent-download-button",
    });
  },
};
