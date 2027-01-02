import { expect, type Page } from "@playwright/test";

/// Ожидает появления руки (locator.isVisible не ждёт — только waitFor).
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

/// Рука знакомства: проходит показ кнопкой «Дальше» до тренировки.
/// Каждый клик ограничен по времени: WASM ре-рендеры гоняются с кликом,
/// и неограниченный click зависает на DETACHED-элементе (см. ACTION_TIMEOUT).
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

/// Завершает руку знакомства, если она показана: на каждом слайде показа
/// нажимает «Уже знаю» (спека: рука исчезает без тренировки и траты
/// лимита). Быстрый путь для BDD-сценариев — полный тренировочный флоу
/// покрывает сценарий «Полный круг руки: показ, тренировка до критерия,
/// завершение урока» в lesson.feature. Возвращает true, когда рука была.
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
