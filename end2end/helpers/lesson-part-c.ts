// Part of `lesson.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { HomePage, LessonPage, WordsPage } from "../pages";
import { skipOnboarding } from "./navigation";
import {
  MAX_LESSON_ITERATIONS,
  ACTION_TIMEOUT,
  answerTrainingRating,
} from "./lesson-part-a.ts";

export async function awaitHandVisible(
  page: Page,
  timeout = 30_000,
): Promise<boolean> {
  return page
    .getByTestId("acquaintance-view")
    .waitFor({ state: "visible", timeout })
    .then(() => true)
    .catch(() => false);
}

export async function answerTrainingRemember(page: Page): Promise<boolean> {
  return answerTrainingRating(page, "acquaintance-rating-remember");
}

export async function answerTrainingForgot(page: Page): Promise<boolean> {
  return answerTrainingRating(page, "acquaintance-rating-dont-know");
}

export async function completeTrainingUntilCriterion(
  page: Page,
  maxAnswers = 100,
): Promise<void> {
  const completed = page.getByTestId("acquaintance-completed");
  const lessonComplete = page.getByTestId("lesson-complete-screen");
  for (let i = 0; i < maxAnswers; i++) {
    if (await completed.isVisible().catch(() => false)) break;
    if (await lessonComplete.isVisible().catch(() => false)) break;
    const reveal = page.getByTestId("acquaintance-reveal-btn");
    const revealVisible = await reveal
      .waitFor({ state: "visible", timeout: 1_000 })
      .then(() => true)
      .catch(() => false);
    // Критерий закрыт — reveal исчез: дальше один из двух финальных
    // экранов (переход к ревью либо завершение урока).
    if (!revealVisible) break;
    await answerTrainingRemember(page);
  }
  // Тренировка обязана закончиться одним из финальных экранов
  // (bounded-клики могли проиграть гонку ре-рендеру — здесь это видно
  // сразу).
  await expect(completed.or(lessonComplete)).toBeVisible({ timeout: 15_000 });
}

export async function setupLessonWithCards(page: Page): Promise<LessonPage> {
  await skipOnboarding(page);

  const wordsPage = new WordsPage(page);
  await wordsPage.goto();
  await wordsPage.expectWordsVisible();
  await wordsPage.openAddModal();
  await wordsPage.enterText("私は本を読みます");
  await wordsPage.analyzeText();
  await wordsPage.selectFirstWord();
  await wordsPage.addSelectedWords();
  await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });

  const homePage = new HomePage(page);
  await homePage.goto();
  await homePage.startLesson();

  const lessonPage = new LessonPage(page);

  await expect(lessonPage.lessonPage).toBeVisible({ timeout: 15_000 });
  await expect(lessonPage.lessonError).not.toBeVisible({ timeout: 15_000 });
  await expect(lessonPage.lessonLoading).toBeHidden({ timeout: 30_000 });
  await expect(lessonPage.lessonContent).toBeVisible({ timeout: 15_000 });
  await expect(lessonPage.showAnswerBtn).toBeVisible({ timeout: 15_000 });

  return lessonPage;
}
