import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
  requiredExpect,
  requiredPin,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { detectKind } from "./review-body-detection.ts";

/**
 * The GrammarQuiz review view: a due grammar rule asks for the
 * inflected form of a known verb.
 *
 * This view *is* named by the walk — `lesson-grammar-base-word` is the
 * discriminator under the shared quiz options. The `due-grammar-quiz`
 * preset makes the hand a single grammar card; the catalog pin fixes the
 * view on both viewports. Re-pin by the procedure in `end2end/AGENTS.md`,
 * using that marker as the criterion.
 */
const GOALS: ReadonlySet<string> = new Set([
  "grammar-quiz-question",
  "grammar-quiz-answer",
]);

export const lessonGrammarQuizScenario: ShotScenario = {
  ...descriptors["lesson-grammar-quiz"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-grammar-quiz");
    const order = requiredExpect(pin, "lesson-grammar-quiz");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    // Name the dealt card before framing it: a hand that drifted to
    // another view fails as a pin drift, not as a locator timeout or a
    // silently different frame.
    expectPinnedHand([await detectKind(page)], order, "lesson-grammar-quiz");

    await page
      .getByTestId("lesson-grammar-base-word")
      .waitFor({ state: "visible", timeout: 60_000 });

    await page.waitForTimeout(700);
    const questionShot = await sink.shot("grammar-quiz-question", {
      marker: "lesson-grammar-base-word",
    });

    // Single-select grammar quizzes submit on the option click — there
    // is no submit button (that one belongs to the multi reading quiz).
    await page.getByTestId("quiz-option-0").click({ timeout: 10_000 });
    await expect(page.getByTestId("quiz-result-body")).toBeVisible({
      timeout: 20_000,
    });
    await page
      .getByTestId("lesson-card-next-btn")
      .waitFor({ state: "visible", timeout: 20_000 });
    await page.waitForTimeout(700);
    const answerShot = await sink.shot("grammar-quiz-answer", {
      marker: "lesson-card-next-btn",
    });

    const captured = new Set<string>();
    if (questionShot.file !== "") captured.add("grammar-quiz-question");
    if (answerShot.file !== "") captured.add("grammar-quiz-answer");
    expectPinnedGoals(captured, GOALS, order.withinCards);
  },
};
