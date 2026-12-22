import { expect, type Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { pinnedLessonRoute, requiredPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { ADVANCES, isVisible } from "./review-body.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";

/** The question and the result of the multi-choice quiz. */
const GOALS: ReadonlySet<string> = new Set(["multi-quiz", "multi-quiz-result"]);

/**
 * A multi-choice quiz: two selected tiles stay selected at once. A
 * single-choice quiz clears the first tile on the second click, so the
 * selection count is the DOM discriminator (the options carry no view
 * test-id of their own).
 *
 * The submit button separates the multi variant from the single one — a
 * single quiz submits on the option click — so the pinned walk can pass the
 * single cards instead of re-entering the lesson for another draw.
 */
export const lessonQuizMultiScenario: ShotScenario = {
  ...descriptors["lesson-quiz-multi"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-quiz-multi");
    const done = new Set<string>();
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await walkPinnedHand(page, "lesson-quiz-multi", pin, {
      goals: GOALS,
      advances: ADVANCES,
      visit: async (current) => {
        // The two frames are separate goals: a result frame that did not
        // settle keeps the next multi card in play.
        if (done.has("multi-quiz") && done.has("multi-quiz-result")) return [];
        const submit = current.getByTestId("quiz-submit-btn");
        if (!(await isVisible(submit, 1_500))) return [];
        const first = current.getByTestId("quiz-option-0");
        if (!(await isVisible(first, 1_500))) return [];
        await first.click({ timeout: 4_000 });
        await current.getByTestId("quiz-option-1").click({ timeout: 4_000 });
        if ((await selectedOptions(current)) < 2) return [];
        await current.waitForTimeout(700);
        const captured: string[] = [];
        if (!done.has("multi-quiz")) {
          const question = await sink.shot("multi-quiz-question", {
            marker: "quiz-option-1",
          });
          if (question.file !== "") captured.push("multi-quiz");
        }
        await submit.click({ timeout: 4_000 }).catch(() => undefined);
        await expect(current.getByTestId("quiz-result-body")).toBeVisible({
          timeout: 10_000,
        });
        // uwuwu#2994: the answer is read in the card body — the options
        // stay mounted as marked result tiles, the verdict strip is gone.
        const marks = await resultMarks(current);
        expect(
          marks.total,
          "every option stays on the result side as a result tile",
        ).toBeGreaterThan(0);
        expect(
          marks.correct,
          "the result body marks the correct readings",
        ).toBeGreaterThan(0);
        expect(
          marks.strip,
          "no verdict strip below the card",
        ).toBe(0);
        const result = await sink.shot("multi-quiz-result", {
          marker: "quiz-result-body",
        });
        if (result.file !== "") captured.push("multi-quiz-result");
        for (const goal of captured) done.add(goal);
        return captured;
      },
    });
  },
};

/** Result tiles by mark, plus the count of verdict strips (0 is the contract). */
async function resultMarks(page: Page): Promise<{
  total: number;
  correct: number;
  strip: number;
}> {
  return await page.evaluate(() => {
    const tiles = document.querySelectorAll('[data-testid^="quiz-option-result-"]');
    return {
      total: tiles.length,
      correct: [...tiles].filter((el) =>
        el.classList.contains("quiz-option-correct"),
      ).length,
      strip: document.querySelectorAll('[data-testid="quiz-feedback-strip"]').length,
    };
  });
}

/**
 * The selected tiles carry the olive accent class — a stable marker would
 * need a product attribute (test id / aria-pressed) on the option, and the
 * product is out of this task's scope.
 */
async function selectedOptions(page: Page): Promise<number> {
  return await page
    .locator('[data-testid^="quiz-option-"]')
    .evaluateAll(
      (elements) =>
        elements.filter((element) => element.className.includes("accent-olive"))
          .length,
    );
}
