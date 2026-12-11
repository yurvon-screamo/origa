import { expect } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
  requiredPin,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { detectKind } from "./review-body.ts";

/**
 * The Reversed review view: the question is the native-language side,
 * the answer is the Japanese word.
 *
 * The view has no test id of its own — the walk names such a card
 * `normal` (see `shots/pin.ts`). The proof is therefore the pinned hand
 * plus the two frames: the front shows the translation as the prompt
 * (no CJK on the question side), the answer shows the Japanese word.
 * The `due-card-forms` preset makes the hand a single known verb, so
 * the catalog pin fixes one view on both viewports; re-pin by the procedure
 * in `end2end/AGENTS.md`, using the visible prompt as the criterion.
 */
const GOALS: ReadonlySet<string> = new Set([
  "card-reversed-front",
  "card-reversed-answer",
]);

const CJK = /[\u3040-\u30ff\u3400-\u9fff]/;

export const lessonCardReversedScenario: ShotScenario = {
  ...descriptors["lesson-card-reversed"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-card-reversed");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    // Name the dealt card before framing it: a hand that drifted to
    // another view fails as a pin drift, not as a locator timeout or a
    // silently different frame.
    expectPinnedHand([await detectKind(page)], pin.expect);

    await page
      .getByTestId("lesson-show-answer-btn")
      .waitFor({ state: "visible", timeout: 60_000 });

    const front = await page
      .locator('[data-testid="lesson-card-root"]')
      .innerText();
    expect(
      front,
      "the reversed prompt is the translation, not Japanese",
    ).not.toMatch(CJK);
    await page.waitForTimeout(700);
    const frontShot = await sink.shot("card-reversed-front", {
      marker: "lesson-show-answer-btn",
    });

    await page.getByTestId("lesson-show-answer-btn").click({ timeout: 10_000 });
    await page
      .getByTestId("lesson-rating-btn-again")
      .waitFor({ state: "visible", timeout: 20_000 });
    const answer = await page
      .locator('[data-testid="lesson-card-root"]')
      .innerText();
    expect(answer, "the reversed answer is the Japanese word").toMatch(CJK);
    await page.waitForTimeout(700);
    const answerShot = await sink.shot("card-reversed-answer", {
      marker: "lesson-rating-btn-again",
    });

    const captured = new Set<string>();
    if (frontShot.file !== "") captured.add("card-reversed-front");
    if (answerShot.file !== "") captured.add("card-reversed-answer");
    expectPinnedGoals(captured, GOALS, pin.expect.withinCards);
  },
};
