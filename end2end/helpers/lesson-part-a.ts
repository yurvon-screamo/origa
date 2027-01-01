// Part of `lesson.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";

export const MAX_LESSON_ITERATIONS = 50;

export const ACTION_TIMEOUT = 10_000;

export async function answerTrainingRating(
  page: Page,
  button: string,
): Promise<boolean> {
  const answer = page.getByTestId("acquaintance-training-answer");
  const rating = page.getByTestId(button);
  const finals = page
    .getByTestId("acquaintance-completed")
    .or(page.getByTestId("lesson-complete-screen"));
  for (let attempt = 0; attempt < 8; attempt++) {
    if (await finals.isVisible().catch(() => false)) return true;
    const answerVisible = await answer
      .waitFor({ state: "visible", timeout: 700 })
      .then(() => true)
      .catch(() => false);
    if (!answerVisible) {
      await page
        .getByTestId("acquaintance-reveal-btn")
        .click({ timeout: 1500 })
        .catch(() => null);
      continue;
    }
    // Ответ открыт. Рейтинга нет — окно финиша руки: ждём финальный
    // экран (карточка заморожена, кликать больше нечего).
    const ratingVisible = await rating
      .waitFor({ state: "visible", timeout: 700 })
      .then(() => true)
      .catch(() => false);
    if (!ratingVisible) {
      if (
        await finals
          .waitFor({ state: "visible", timeout: 2500 })
          .then(() => true)
          .catch(() => false)
      ) {
        return true;
      }
      continue;
    }
    await rating.click({ timeout: 1500 }).catch(() => null);
    const recorded = await answer
      .waitFor({ state: "hidden", timeout: 2500 })
      .then(() => true)
      .catch(() => false);
    if (recorded) return true;
    // Ответ не скрылся: либо гонка ре-рендера (повторим на следующей
    // итерации), либо финальный ответ — следующий проход увидит
    // финальный экран или скрытый рейтинг.
  }
  return false;
}
