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
        await expect(current.getByTestId("quiz-feedback-strip")).toBeVisible({
          timeout: 10_000,
        });
        // uwuwu#2251: exactly one 4px accent border in the strip
        // subtree — the root's verdict stripe. Ledger rows (selected /
        // missed / extra) must not add their own 4px accent; 1px
        // structural borders (row tag, dashed missed-mark) excluded.
        const accentCount = await accentBorderCount(current);
        expect(
          accentCount,
          "the multi-quiz strip carries a single 4px verdict stripe",
        ).toBe(1);
        const result = await sink.shot("multi-quiz-result", {
          marker: "quiz-feedback-strip",
        });
        if (result.file !== "") captured.push("multi-quiz-result");
        for (const goal of captured) done.add(goal);
        return captured;
      },
    });
  },
};

/**
 * Count of 4px left borders in the feedback strip subtree (the strip
 * root's verdict stripe is the only legitimate one).
 */
async function accentBorderCount(page: Page): Promise<number> {
  return await page.evaluate(() => {
    const strip = document.querySelector('[data-testid="quiz-feedback-strip"]');
    if (!strip) return -1;
    const elements = [strip, ...strip.querySelectorAll("*")];
    return elements.filter(
      (el) => getComputedStyle(el).borderLeftWidth === "4px",
    ).length;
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
