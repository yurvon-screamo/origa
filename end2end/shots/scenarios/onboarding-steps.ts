import { expect, type Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * Stepper adjacency gaps measured from rendered rects: desktop (>=1280px)
 * every neighbour pair >= 8px, mobile every pair >= 4px, and the row stays
 * inside the card frame (2261).
 */
async function assertStepperLayout(page: Page): Promise<void> {
  const viewport = page.viewportSize();
  const minGap = viewport && viewport.width >= 1280 ? 8 : 4;
  const result = await page
    .getByTestId("onboarding-stepper")
    .evaluate((stepper: HTMLElement) => {
      const card = document.querySelector<HTMLElement>(
        '[data-testid="onboarding-card"]',
      );
      const kids = Array.from(stepper.children).map((el) =>
        el.getBoundingClientRect(),
      );
      let minSeen = Number.POSITIVE_INFINITY;
      for (let i = 1; i < kids.length; i++) {
        minSeen = Math.min(minSeen, kids[i].left - kids[i - 1].right);
      }
      const row = stepper.getBoundingClientRect();
      const insideCard =
        !card ||
        (row.left >= card.getBoundingClientRect().left - 1 &&
          row.right <= card.getBoundingClientRect().right + 1);
      return { minSeen, insideCard };
    });
  expect(result.minSeen).toBeGreaterThanOrEqual(minGap);
  expect(result.insideCard).toBe(true);
}

/** The onboarding wizard steps, captured before any import starts. */
export const onboardingStepsScenario: ShotScenario = {
  ...descriptors["onboarding-steps"],
  async run({ page }, sink) {
    await expect(page.getByTestId("onboarding-intro-step")).toBeVisible({
      timeout: 60_000,
    });
    await assertStepperLayout(page);
    await sink.shot("step-intro", { marker: "onboarding-intro-step" });

    await page.getByTestId("onboarding-next").click();
    await expect(page.getByTestId("onboarding-load-step")).toBeVisible({
      timeout: 15_000,
    });
    await sink.shot("step-load", { marker: "onboarding-load-step" });

    // Keyboard path: the native radio group must move the mark with the
    // arrow key from the default (Light) to the next option (2467).
    await page.getByTestId("daily-load-option-light-radio").focus();
    await page.keyboard.press("ArrowDown");
    await expect(
      page.getByTestId("daily-load-option-medium-radio"),
    ).toBeChecked();
    // No single test-id can express "all checked radios in the group".
    const loadCheckedCount = await page
      .locator(
        '[data-testid="onboarding-load-step"] input[type="radio"]:checked',
      )
      .count();
    expect(loadCheckedCount).toBe(1);

    await page.getByTestId("onboarding-next").click();
    await expect(page.getByTestId("onboarding-jlpt-step")).toBeVisible({
      timeout: 15_000,
    });
    await page.getByTestId("jlpt-option-n5").click();
    await expect(page.getByTestId("jlpt-option-n5-radio")).toBeChecked();

    // Keyboard path: the native radio group must move the mark with the
    // arrow key (the input is focusable, only visually clipped).
    await page.getByTestId("jlpt-option-n5-radio").focus();
    await page.keyboard.press("ArrowRight");
    await expect(page.getByTestId("jlpt-option-n4-radio")).toBeChecked();
    // No single test-id can express "all checked radios in the group".
    const checkedCount = await page
      .locator(
        '[data-testid="onboarding-jlpt-step"] input[type="radio"]:checked',
      )
      .count();
    expect(checkedCount).toBe(1);

    // The JLPT heading carries the comma in the ru locale.
    await expect(page.getByTestId("jlpt-step-title")).toContainText("JLPT,");

    await assertStepperLayout(page);
    await sink.shot("step-jlpt", { marker: "onboarding-jlpt-step" });

    await page.getByTestId("onboarding-next").click();
    await expect(page.getByTestId("onboarding-apps-step")).toBeVisible({
      timeout: 15_000,
    });
    await sink.shot("step-apps", { marker: "onboarding-apps-step" });

    await page.getByTestId("onboarding-next").click();
    await expect(page.getByTestId("onboarding-progress-step")).toBeVisible({
      timeout: 15_000,
    });
    await sink.shot("step-progress", { marker: "onboarding-progress-step" });

    await page.getByTestId("onboarding-next").click();
    await expect(page.getByTestId("onboarding-summary-step")).toBeVisible({
      timeout: 15_000,
    });
    await sink.shot("step-summary", { marker: "onboarding-summary-step" });
  },
};
