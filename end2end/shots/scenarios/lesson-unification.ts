import type { Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotSink } from "../types.ts";
import { clickFirstVisible } from "./review-body-detection.ts";

/** Presentation slides to click through before the training takes over. */
const PRESENTATION_BUDGET = 12;
/** Training rounds to drive; two are captured, the rest goes to completion. */
const TRAINING_BUDGET = 60;

/** One marker frame: what to wait for, what to call it, how to fail. */
interface FrameRequest {
  testId: string;
  name: string;
  timeout: number;
  missing: string;
}

/** Waits a marker out and frames it; a marker that never settled is fatal. */
async function frameMarker(
  page: Page,
  sink: ShotSink,
  request: FrameRequest,
): Promise<void> {
  const marker = page.getByTestId(request.testId);
  const visible = await marker
    .waitFor({ state: "visible", timeout: request.timeout })
    .then(() => true)
    .catch(() => false);
  if (!visible) throw new Error(request.missing);
  await page.waitForTimeout(700);
  await sink.shot(request.name, { marker: request.testId });
}

/** Waits the acquaintance hand out and frames its first slide. */
async function openHand(page: Page, sink: ShotSink): Promise<void> {
  // The hand appears after the lesson data prep — allow a long window.
  // `acquaintance-view` wraps the whole hand (the first slide may be a
  // word, kanji, grammar or counter slide).
  await frameMarker(page, sink, {
    testId: "acquaintance-view",
    name: "acquaintance-presentation",
    timeout: 180_000,
    missing: "the acquaintance hand must be on screen",
  });
}

/** Presentation → Next through the slides until the training takes over. */
async function skipPresentation(page: Page): Promise<void> {
  for (let index = 0; index < PRESENTATION_BUDGET; index++) {
    const training = await page
      .getByTestId("acquaintance-training")
      .isVisible({ timeout: 1_000 })
      .catch(() => false);
    if (training) break;
    const next = page.getByTestId("acquaintance-next-btn");
    if (!(await next.isVisible().catch(() => false))) break;
    await next.click({ timeout: 3_000 });
    await page.waitForTimeout(700);
  }
}

/** Training: reveal the answer and self-assess. Two rounds are captured. */
async function captureTraining(page: Page, sink: ShotSink): Promise<void> {
  let rounds = 0;
  for (let index = 0; index < TRAINING_BUDGET; index++) {
    const training = await page
      .getByTestId("acquaintance-training")
      .isVisible()
      .catch(() => false);
    if (!training) break;
    const revealed = await clickFirstVisible(
      page,
      ["acquaintance-reveal-btn"],
      2_000,
    );
    if (revealed) {
      rounds += 1;
      if (rounds <= 2) {
        await page.waitForTimeout(700);
        await sink.shot(`acquaintance-training-answer-${rounds}`, {
          marker: "acquaintance-training",
        });
      }
    }
    const rated = await clickFirstVisible(
      page,
      [
        "acquaintance-rating-remember",
        "acquaintance-reveal-btn",
        "acquaintance-next-btn",
      ],
      2_000,
    );
    if (!rated) await page.waitForTimeout(500);
  }
}

/** The hand closes into the completion screen; the final frame proves it. */
async function expectComplete(page: Page, sink: ShotSink): Promise<void> {
  // The acquaintance hand closes into the lesson complete screen: a fresh
  // user has no due review cards, so a review body has no row of its own
  // here — `lesson-review-body` holds that proof on a due profile.
  await frameMarker(page, sink, {
    testId: "lesson-complete-screen",
    name: "lesson-complete",
    timeout: 20_000,
    missing:
      "lesson-unification: the acquaintance hand must close into the completion screen",
  });
}

/**
 * The unified lesson surfaces: the acquaintance presentation, the
 * training rounds with the revealed answer, the completion screen and the
 * review body cards.
 */
export const lessonUnificationScenario: ShotScenario = {
  ...descriptors["lesson-unification"],
  async run({ page }, sink) {
    // The lesson route builds its own hand.
    await page.goto("/lesson");
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    await openHand(page, sink);
    await skipPresentation(page);
    await captureTraining(page, sink);
    await expectComplete(page, sink);
  },
};
