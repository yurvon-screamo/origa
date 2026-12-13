import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAppReady } from "./simple-page.ts";

/** The profile page — personal data and the settings card. */
export const profileScenario: ShotScenario = {
  ...descriptors["profile"],
  async run({ page }, sink) {
    await page.goto("/profile");
    await expect(page.getByTestId("profile-page")).toBeVisible({
      timeout: 60_000,
    });
    await expect(page.getByTestId("profile-personal-data")).toBeVisible({
      timeout: 15_000,
    });
    await waitForAppReady(page);
    await sink.shot("profile-form", { marker: "profile-personal-data" });
    const settings = page.getByTestId("profile-settings");
    await expect(settings).toBeVisible();
    await settings.scrollIntoViewIfNeeded();
    await sink.shot("profile-settings", { marker: "profile-settings" });
  },
};
