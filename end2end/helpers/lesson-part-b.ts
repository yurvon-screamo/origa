// Part of `lesson.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { HomePage, LessonPage, WordsPage } from "../pages";
import {
  MAX_LESSON_ITERATIONS,
  ACTION_TIMEOUT,
  answerTrainingRating,
} from "./lesson-part-a.ts";

export async function rateCardUntilDone(
  lessonPage: LessonPage,
  rating: "again" | "good",
  maxIterations = MAX_LESSON_ITERATIONS,
): Promise<void> {
  for (let i = 0; i < maxIterations; i++) {
    const isComplete = await lessonPage.completeScreen
      .isVisible()
      .catch(() => false);
    if (isComplete) break;
    try {
      await lessonPage.showAnswer();
      await lessonPage.rate(rating);
      await expect(
        lessonPage.showAnswerBtn.or(lessonPage.completeScreen),
      ).toBeVisible({
        timeout: 5000,
      });
    } catch {
      break;
    }
  }
}

export async function completeLessonFlexible(
  lessonPage: LessonPage,
  page: Page,
  maxIterations = MAX_LESSON_ITERATIONS,
): Promise<void> {
  for (let i = 0; i < maxIterations; i++) {
    const isComplete = await lessonPage.completeScreen
      .isVisible()
      .catch(() => false);
    if (isComplete) break;

    // Pure-manual advance (ADR-051): after submitting a quiz/yesno
    // answer the user is held on the feedback card until they click
    // "Next" (or press Space/Enter). The check MUST run before the
    // `anyInteractive` wait below: on VOCABULARY quiz cards the options
    // are hidden once the result is shown (quiz_card.rs renders either
    // QuizOptions or the quiz feedback strip (answer ledger), never both), so during the
    // feedback phase NO interactive element from `anyInteractive` is
    // visible and the wait would time out. Phrase quizzes keep their
    // options visible — hence the separate check (never both in one
    // `.or()`, which would trip Playwright strict mode; see below).
    if (await lessonPage.lessonCardNextBtn.isVisible().catch(() => false)) {
      await lessonPage.clickNextCard().catch(() => {});
      continue;
    }

    // `anyInteractive` deliberately excludes `lessonCardNextBtn`: after
    // submitting a phrase quiz both the (still-visible) quiz options
    // and the freshly-shown NextCardButton are in the DOM, so including
    // both in the same `.or()` chain would trip Playwright strict mode.
    const anyInteractive = lessonPage.showAnswerBtn
      .or(lessonPage.quizOptions[0])
      .or(lessonPage.yesnoYesBtn)
      .or(lessonPage.completeScreen);
    await expect(anyInteractive).toBeVisible({ timeout: 15_000 });

    if (await lessonPage.completeScreen.isVisible().catch(() => false)) break;

    if (await lessonPage.showAnswerBtn.isVisible().catch(() => false)) {
      await lessonPage.showAnswer();
      await lessonPage.rate("good");
    } else if (await lessonPage.quizOptions[0].isVisible().catch(() => false)) {
      await lessonPage.selectQuizOption(0);
    } else if (await lessonPage.yesnoYesBtn.isVisible().catch(() => false)) {
      await lessonPage.yesnoYesBtn.click({ timeout: ACTION_TIMEOUT });
    } else {
      break;
    }
  }
}
