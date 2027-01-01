// Part of `lesson.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, LessonPage, WordsPage } from "../../pages";
import {
  answerTrainingForgot,
  answerTrainingRemember,
  awaitHandVisible,
  completeAcquaintanceHandIfPresent,
  completeLessonFlexible,
  completeTrainingUntilCriterion,
  runAcquaintancePresentation,
} from "../../helpers/lesson";

Then("фронт тренировки показывает слово или аудио", async ({ page }) => {
  const front = page.getByTestId("acquaintance-training-front");
  await front.waitFor({ state: "visible", timeout: 10_000 });
  const japanese = /[\u3040-\u30ff\u4e00-\u9faf]/;
  const audioButton = front.getByTestId("acquaintance-audio-front-play");

  // Текстовый фронт на Forward даёт и проигрыш монеты при доступном
  // аудио, и недоступность аудио. Три исхода пробы:
  //   звук    — кнопка повтора видна, текст слова спрятан;
  //   тишина  — текстовый фронт со словом, кнопки нет;
  //   ошибка  — сбой DOM-опроса: исключение падает шаг с причиной.
  const state = { audioCount: 0, text: "" };
  try {
    await expect
      .poll(
        async () => {
          state.audioCount = await audioButton.count();
          state.text = (await front.textContent()) ?? "";
          return state.audioCount > 0 || japanese.test(state.text);
        },
        { timeout: 1_000, intervals: [50, 100, 200] },
      )
      .toBe(true);
  } catch (error) {
    throw new Error(
      `фронт тренировки: сбой DOM-опроса или за 1 с не показаны слово и кнопка аудио: ${String(error)}`,
      { cause: error },
    );
  }

  // Текстовую ветку доказал poll: слово видно, кнопки аудио нет.
  if (state.audioCount > 0) {
    expect(state.audioCount, "аудио-фронт: ровно одна кнопка повтора").toBe(1);
    await expect(audioButton, "аудио-фронт: кнопка видима").toBeVisible();
    expect(state.text, "аудио-фронт прячет японское слово").not.toMatch(
      japanese,
    );
  }
});

When("оценивает каждую карточку как Good", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  // Новые карты идут через руку знакомства (acquaintance): проходим её
  // честно (показ → тренировка до критерия → переходный экран), после
  // чего добиваем классический урок рейтингом Good. Ревью карт руки
  // назначены на завтра — сразу после перехода урок обычно пуст.
  // Bounded wait (не мгновенный снапшот): рука может смонтироваться
  // позже проверки — иначе шаг молча ушёл бы в классическую ветку.
  if (await awaitHandVisible(page, 5_000)) {
    await runAcquaintancePresentation(page);
    await completeTrainingUntilCriterion(page);
    // Completed-экран монтируется ПОСЛЕ завершения персистенции руки
    // (фикс #462: сейв до stage=Completed) — кнопка «К повторению»
    // существует только у зафиксированного состояния, полная
    // перезагрузка следующим шагом уже не может обогнать запись.
    // При пустом ревью переходного экрана нет: рука закрывает урок
    // сразу экраном завершения — кнопки «К повторению» тоже нет.
    const toReviews = page.getByTestId("acquaintance-to-reviews-btn");
    if (await toReviews.isVisible().catch(() => false)) {
      await toReviews.click({ timeout: 5_000 });
    }
  }
  if (await lessonPage.lessonContent.isVisible().catch(() => false)) {
    await completeLessonFlexible(lessonPage, page);
  }
});

Then("содержимое урока занимает полную высоту", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonPage).toBeVisible({ timeout: 15_000 });
  await expect(lessonPage.lessonLoading).toBeHidden({ timeout: 30_000 });
  // Для нового юзера урок — это рука знакомства: слайд + панель действий.
  const handVisible = await page
    .getByTestId("acquaintance-view")
    .waitFor({ state: "visible", timeout: 15_000 })
    .then(() => true)
    .catch(() => false);
  if (handVisible) {
    const hand = page.getByTestId("acquaintance-view");
    const handHeight = await hand.evaluate(
      (el) => (el as HTMLElement).clientHeight,
    );
    expect(handHeight).toBeGreaterThan(500);
    return;
  }
  await expect(lessonPage.lessonContent).toBeVisible({ timeout: 15_000 });
  const height = await lessonPage.lessonContent.evaluate(
    (el) => (el as HTMLElement).clientHeight,
  );
  expect(height).toBeGreaterThan(700);
});
