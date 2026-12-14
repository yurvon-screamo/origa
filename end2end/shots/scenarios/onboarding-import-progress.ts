import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { waitForScoringReady } from "../../helpers/onboarding.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The live import progress on the summary step.
 *
 * The corpus bodies pay a simulated network round trip, so the phase
 * line under the import button (Загрузка наборов k/N…) stays visible
 * long enough to capture — and the pipeline still has to land on the
 * scoring step, which is the end-to-end proof the import completes.
 *
 * The progress budget is minutes, not seconds: on a debug WASM build the
 * tokenizer warmup (ensure_tokenizer_loaded inside the import callback)
 * can outlast a short wait, and until it concludes no phase event exists
 * by design.
 */
export const onboardingImportProgressScenario: ShotScenario = {
  ...descriptors["onboarding-import-progress"],
  async run({ page }, sink) {
    await page.route("**/well_known_set/**", async (route) => {
      await new Promise((resolve) => setTimeout(resolve, 800));
      await route.continue();
    });

    await page.getByTestId("onboarding-import").click();

    // The bar renders from the importing flag, so it must be visible before
    // the first progress event (tokenizer warmup window) — not only once
    // the counter line appears.
    const bar = page.getByTestId("onboarding-import-progress-bar");
    await expect(bar).toBeVisible({ timeout: 60_000 });
    await expect(page.getByTestId("summary-step-title")).toHaveText(
      "Идёт импорт",
      {
        timeout: 15_000,
      },
    );
    const opacity = await page
      .getByTestId("onboarding-import")
      .evaluate((el: HTMLElement) => Number(getComputedStyle(el).opacity));
    expect(opacity).toBeGreaterThanOrEqual(0.7);

    const progress = page.getByTestId("onboarding-import-progress");
    await expect(progress).toBeVisible({ timeout: 600_000 });
    const fillWidth = await bar.evaluate((el: HTMLElement) => {
      const fill = el.querySelector(".progress-fill");
      return fill ? fill.getBoundingClientRect().width : 0;
    });
    expect(fillWidth).toBeGreaterThan(0);

    // Counted phase carries its value in aria (2261 review): valuenow is
    // clamped to valuemax, so AT never announces more than the total.
    const ariaNow = Number(await bar.getAttribute("aria-valuenow"));
    const ariaMax = Number(await bar.getAttribute("aria-valuemax"));
    expect(ariaMax).toBeGreaterThan(0);
    expect(ariaNow).toBeGreaterThanOrEqual(0);
    expect(ariaNow).toBeLessThanOrEqual(ariaMax);

    await page.waitForTimeout(500);
    await sink.shot("progress", { marker: "onboarding-import-progress" });

    await waitForScoringReady(page, 600_000);
    await sink.shot("scoring", { marker: "onboarding-page" });
  },
};
