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

Then("отображается страница урока с карточкой", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonPage).toBeVisible({ timeout: 15_000 });
  // Новый юзер начинает урок с руки знакомства — её слайд и есть карточка.
  const handVisible = await page
    .getByTestId("acquaintance-view")
    .waitFor({ state: "visible", timeout: 15_000 })
    .then(() => true)
    .catch(() => false);
  if (handVisible) return;
  await expect(lessonPage.lessonError).not.toBeVisible({ timeout: 15_000 });
  await expect(lessonPage.lessonLoading).toBeHidden({ timeout: 30_000 });
  await expect(lessonPage.lessonContent).toBeVisible({ timeout: 15_000 });
});

When("нажимает кнопку показа ответа тренировки", async ({ page }) => {
  const reveal = page.getByTestId("acquaintance-reveal-btn");
  const ready = await reveal
    .waitFor({ state: "visible", timeout: 20_000 })
    .then(() => true)
    .catch(() => false);
  if (!ready) {
    const trainingCount = await page
      .getByTestId("acquaintance-training")
      .count();
    const answerCount = await page
      .getByTestId("acquaintance-training-answer")
      .count();
    throw new Error(
      `reveal-btn not shown in 20s: training=${trainingCount}, answer=${answerCount}`,
    );
  }
  await reveal.click({ timeout: 5_000 });
});

Then("подписи кнопок оценки не обрезаются", async ({ page }) => {
  const labels = await page
    .getByTestId(/acquaintance-rating-/)
    .locator(".btn-text")
    .evaluateAll((nodes) =>
      nodes.map((node) => ({
        text: node.textContent?.trim() ?? "",
        clipped: node.scrollWidth > node.clientWidth + 1,
      })),
    );
  expect(labels, "кнопки оценки должны содержать подписи").not.toHaveLength(0);
  expect(
    labels.filter((label) => label.clipped),
    `подписи не должны обрезаться: ${JSON.stringify(labels)}`,
  ).toEqual([]);
});

When(
  "пользователь отвечает в тренировке «Помню» только по первой карте до закрытия",
  async ({ page, acqTargetCard }) => {
    const training = page.getByTestId("acquaintance-training");
    await training.waitFor({ state: "visible", timeout: 10_000 });
    acqTargetCard.value = (await training.getAttribute("data-card-id")) ?? null;
    // На целевой карте — «Помню», на остальных — «Не помню»: соседи
    // не должны закрыть Forward, иначе смена подфазы сбросит шкалы и
    // полоса потеряет закрытую карту ещё до ассерта.
    for (let i = 0; i < 40; i++) {
      const current = (await training.getAttribute("data-card-id")) ?? "";
      const recorded =
        current === acqTargetCard.value
          ? await answerTrainingRemember(page)
          : await answerTrainingForgot(page);
      expect(recorded, `ответ №${i + 1} не записался`).toBe(true);
      const closed = Number(
        (await page
          .getByTestId("acquaintance-strip")
          .getAttribute("aria-valuenow")) ?? "0",
      );
      if (closed >= 1) return;
    }
    throw new Error("первая карта не закрыла критерий за 40 ответов");
  },
);
