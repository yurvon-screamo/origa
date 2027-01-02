import { expect, type Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import {
  expectPinnedHand,
  pinnedLessonRoute,
  requiredExpect,
  requiredPin,
} from "../pin.ts";
import type { LessonKind } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { ADVANCES, REVEALS, advanceStep } from "./review-body.ts";
import { isVisible, settledKind } from "./review-body-detection.ts";

/**
 * The three outcomes of the single word quiz (uwuwu#2994): a miss shows
 * the struck wrong pick above the answer body, a correct answer and
 * «не знаю» show the answer body alone (the latter with the
 * «Правильный ответ» label). The hand is the `due-hard-words` hand of
 * lesson-review-body (seed 11): its word quizzes come up on their own,
 * the walk answers each with the outcome still missing.
 */
const GOALS: ReadonlySet<string> = new Set([
  "word-quiz-miss",
  "word-quiz-correct",
  "word-quiz-dont-know",
]);

type Outcome = "miss" | "correct" | "dont-know";

/** A single word quiz: option buttons, no submit button (the multi
 * variant), no kanji glyph (the kanji reading quiz), no player. */
async function isWordQuiz(page: Page): Promise<boolean> {
  if (!(await isVisible(page.getByTestId("quiz-option-0"), 1_500))) {
    return false;
  }
  if (await isVisible(page.getByTestId("quiz-submit-btn"), 300)) return false;
  if (await isVisible(page.getByTestId("lesson-quiz-kanji"), 300)) {
    return false;
  }
  if (await isVisible(page.getByTestId("phrase-audio-player"), 300)) {
    return false;
  }
  return true;
}

async function outcomeOf(
  page: Page,
  answer: "option" | "dont-know",
): Promise<Outcome> {
  if (answer === "dont-know") {
    await page.getByTestId("quiz-dont-know-btn").click({ timeout: 5_000 });
    return "dont-know";
  }
  await page.getByTestId("quiz-option-0").click({ timeout: 5_000 });
  const body = page.getByTestId("quiz-result-body");
  await body.waitFor({ state: "attached", timeout: 10_000 });
  const struck = Number(await body.getAttribute("data-quiz-struck"));
  return struck > 0 ? "miss" : "correct";
}

export const lessonWordQuizScenario: ShotScenario = {
  ...descriptors["lesson-word-quiz"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-word-quiz");
    const done = new Set<Outcome>();
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    const order = requiredExpect(pin, "lesson-word-quiz");
    const seen: LessonKind[] = [];
    for (let card = 1; card <= order.withinCards; card++) {
      if (
        await page
          .getByTestId("lesson-complete-screen")
          .isVisible()
          .catch(() => false)
      ) {
        break;
      }
      const kind = await settledKind(page);
      if (kind !== "unknown") seen.push(kind);
      console.log(`[shots] card ${card}: kind ${kind}`);
      if (done.size < GOALS.size && (await isWordQuiz(page))) {
        // «Не знаю» first (one control, deterministic); then option
        // clicks until both the miss and the correct answer landed.
        const answer: "option" | "dont-know" = done.has("dont-know")
          ? "option"
          : "dont-know";
        const outcome = await outcomeOf(page, answer);
        if (!done.has(outcome)) {
          await page
            .getByTestId("lesson-card-next-btn")
            .waitFor({ state: "visible", timeout: 10_000 });
          await page.waitForTimeout(700);
          // The marker is the result body: its answer line is the
          // visible part in every outcome.
          const shot = await sink.shot(`word-quiz-${outcome}`, {
            marker: "quiz-result-body",
          });
          if (shot.file !== "") done.add(outcome);
        }
      }
      if (done.size === GOALS.size) break;
      // Every known control with the long probe budget — the sampling
      // walk of the review body, so a slow answer side does not end
      // the walk before the next word quiz.
      const advanced = await advanceStep(
        page,
        card,
        { reveals: REVEALS, advances: ADVANCES },
        3_000,
      );
      if (advanced === "stop") break;
    }
    expectPinnedHand(seen, order, "lesson-word-quiz");
    expect(done.size, "the three word-quiz outcomes are framed").toBe(
      GOALS.size,
    );
  },
};
