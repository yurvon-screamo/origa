import { expect, type Page } from "@playwright/test";

/// Один ответ тренировки: жмёт «Показать» → кнопку рейтинга `button`,
/// пока ответ не запишется. Признак записи — панель ответа скрылась
/// (ре-рендер после do_rate смонтировал фронт следующей карты): если
/// клик проиграл гонку WASM ре-рендеру, панель остаётся видимой и
/// попытка повторяется.
/// Финальный ответ — особый случай: карточка замораживается с открытым
/// ответом (кнопки рейтинга скрыты окном финиша), и флоу завершает
/// экран «Знакомство завершено»/завершения урока — повторные клики
/// по замороженной карте не нужны.
async function answerTrainingRating(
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

/// Один ответ тренировки «Помню» (см. `answerTrainingRating`).
export async function answerTrainingRemember(page: Page): Promise<boolean> {
  return answerTrainingRating(page, "acquaintance-rating-remember");
}

/// Один ответ тренировки «Не помню» (см. `answerTrainingRating`).
export async function answerTrainingForgot(page: Page): Promise<boolean> {
  return answerTrainingRating(page, "acquaintance-rating-dont-know");
}

/// Полный тренировочный круг руки: отвечает «Помню» на каждую карту,
/// пока критерий не закроет тренировку. Концовка зависит от ревью:
/// непустое — переходный экран «теперь к повторению»
/// (acquaintance-completed), пустое — рука закрывает урок сразу
/// экраном завершения (lesson-complete-screen, без двух слайдов подряд).
/// Замена happy-path из удалённого acquaintance_flow.spec.ts: без
/// fast-path «Уже знаю» — честная ротация reveal→rating, как это делает
/// пользователь (фрагменты круга проверяют «Порядок круга» и «Смена
/// стороны», но не полный проход).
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
