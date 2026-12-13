import { expect } from "@playwright/test";

import { waitForScoringReady } from "../../helpers/onboarding.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";

const COUNTER_TAG = "Счётный суффикс";

/**
 * The counter card in the interactive assessment.
 *
 * The `counter-scoring` preset seeds one new counter card, so the scoring
 * queue opens on it: no walk through the imported corpus is needed. The
 * tag check below is the guard — a scoring queue without the counter
 * card completes the step instead and fails this scenario.
 */
export const counterScoringScenario: ShotScenario = {
  ...descriptors["counter-scoring"],
  async run({ page }, sink) {
    // The screen name must not depend on the run label: the exam model
    // and the registry address screens by `scenario:screen`, and
    // `card-${SHOT_LABEL}` made the key different on every run.
    const variant = process.env.SHOT_COUNTER_VARIANT ?? "after";
    const isBefore = variant === "before";

    await page.goto("/onboarding");
    await expect(page.getByTestId("onboarding-scoring-step")).toBeVisible({
      timeout: 60_000,
    });
    await waitForScoringReady(page, 60_000);
    await waitForSyncToastToDisappear(page);

    const step = page.getByTestId("onboarding-scoring-step");
    // Raw CSS selector: the card tag has no test id in the scoring card
    // markup. A missing tag means the queue has no card to show — the step
    // renders its completion screen instead. Bound the read so an empty
    // queue reaches the named assert below in seconds, not at the test
    // deadline (an hour in the capture driver).
    const tag = step.locator("span.tag").first();
    const cardTag = (
      (await tag.textContent({ timeout: 5_000 }).catch(() => null)) ?? ""
    ).trim();
    const reachedCounter = cardTag === COUNTER_TAG;
    expect(
      reachedCounter,
      "counter card must appear in the seeded scoring queue",
    ).toBe(true);

    // The fix's DOM contract: the counter question is plain text (no
    // dictionary furigana) and the card offers no audio button. On the
    // earlier build the inverse holds.
    if (isBefore) {
      await expect(page.getByTestId("scoring-step-question")).toBeVisible();
      await expect(page.getByTestId("scoring-step-audio")).toBeVisible();
    } else {
      await expect(
        page.getByTestId("scoring-step-question-plain"),
      ).toBeVisible();
      await expect(page.getByTestId("scoring-step-audio")).toHaveCount(0);
    }

    await page.waitForTimeout(500);
    await sink.shot(`card-${variant}`, { marker: "onboarding-scoring-step" });
  },
};
