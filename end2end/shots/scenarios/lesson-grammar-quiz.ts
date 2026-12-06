import { expect } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The GrammarQuiz review view: a due grammar rule asks for the
 * inflected form of a known verb.
 *
 * This view *is* named by the walk — `lesson-grammar-base-word` is the
 * discriminator under the shared quiz options. The `due-grammar-quiz`
 * preset makes the hand a single grammar card; the seed fixes the view
 * on both viewports. Re-pin by the procedure in `end2end/AGENTS.md`,
 * using that marker as the criterion.
 */
// Probe 2026-12-06 on this preset: seed 2 deals the GrammarQuiz view
// (rule ～ます, base word 読む); seeds 1/3/4 draw the plain Normal view.
const SEED = 2;

export const lessonGrammarQuizScenario: ShotScenario = {
  ...descriptors["lesson-grammar-quiz"],
  async run({ page }, sink) {
    await page.goto(`/lesson?seed=${SEED}`);
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await page
      .getByTestId("lesson-grammar-base-word")
      .waitFor({ state: "visible", timeout: 60_000 });

    await page.waitForTimeout(700);
    await sink.shot("grammar-quiz-question", {
      marker: "lesson-grammar-base-word",
    });

    // Single-select grammar quizzes submit on the option click — there
    // is no submit button (that one belongs to the multi reading quiz).
    await page.getByTestId("quiz-option-0").click({ timeout: 10_000 });
    await expect(page.getByTestId("quiz-feedback-strip")).toBeVisible({
      timeout: 20_000,
    });
    await page
      .getByTestId("lesson-card-next-btn")
      .waitFor({ state: "visible", timeout: 20_000 });
    await page.waitForTimeout(700);
    await sink.shot("grammar-quiz-answer", {
      marker: "lesson-card-next-btn",
    });
  },
};
