// Part of `lesson.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import {
  awaitHandVisible,
  answerTrainingRemember,
  answerTrainingForgot,
  completeTrainingUntilCriterion,
  setupLessonWithCards,
} from "./lesson-part-c.ts";

export async function runAcquaintancePresentation(page: Page): Promise<void> {
  await awaitHandVisible(page);
  const nextBtn = page.getByTestId("acquaintance-next-btn");
  for (let i = 0; i < 20; i++) {
    await nextBtn.click({ timeout: 3_000 }).catch(() => null);
    const trainingVisible = await page
      .getByTestId("acquaintance-training")
      .waitFor({ state: "visible", timeout: 1_000 })
      .then(() => true)
      .catch(() => false);
    if (trainingVisible) break;
  }
  // Показ пройден — тренировка обязана открыться (bounded-клик мог
  // проиграть гонку ре-рендеру; здесь это видно сразу, а не в шаге ниже).
  await expect(page.getByTestId("acquaintance-training")).toBeVisible({
    timeout: 15_000,
  });
}

export async function completeAcquaintanceHandIfPresent(
  page: Page,
): Promise<boolean> {
  const handSeen = await awaitHandVisible(page, 30_000);
  if (!handSeen) return false;
  for (let i = 0; i < 20; i++) {
    const know = page.getByTestId("acquaintance-know-btn");
    const knowVisible = await know
      .waitFor({ state: "visible", timeout: 1_000 })
      .then(() => true)
      .catch(() => false);
    if (!knowVisible) break;
    await know.click({ timeout: 3_000 }).catch(() => null);
    await page
      .getByTestId("acquaintance-know-confirm-confirm")
      .click({ timeout: 3_000 })
      .catch(() => null);
    // Модалка закрывается с анимацией; после неё — следующий слайд.
    await page.waitForTimeout(350);
  }
  // Хелпер завершает закрытием руки: дальше либо переходный экран
  // «теперь к повторению» (ревью не пусто), либо экран завершения урока
  // (ревью пусто — рука закрывает урок сразу). Какой именно — сценарии
  // ассертят сами и жмут свои кнопки (или возвращаются).
  const completed = page.getByTestId("acquaintance-completed");
  const lessonComplete = page.getByTestId("lesson-complete-screen");
  await expect(completed.or(lessonComplete)).toBeVisible({ timeout: 15_000 });
  return true;
}
