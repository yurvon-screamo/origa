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
import { expectCenteredInLessonCard } from "../../helpers/lesson-centering.ts";

Then("звук переключён", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.muteButton).toHaveAttribute("data-muted", "true");
});

When("пользователь устанавливает размер экрана планшета", async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 1180 });
});

Then("отображается экран перехода к повторению", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-completed")).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.getByTestId("acquaintance-to-reviews-btn")).toBeVisible();
});

Then("отображается экран завершения урока", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.completeScreen).toBeVisible({ timeout: 15_000 });
});

Then(
  "экран завершения урока центрирован в карточке урока",
  async ({ page }) => {
    await expectCenteredInLessonCard(page, "lesson-complete-screen");
  },
);

When("пользователь продолжает к повторению", async ({ page }) => {
  await page
    .getByTestId("acquaintance-to-reviews-btn")
    .click({ timeout: 5_000 });
});

When(
  "пользователь отвечает в тренировке до полного критерия",
  async ({ page }) => {
    await completeTrainingUntilCriterion(page);
  },
);

Then(
  "отображается содержимое урока или пустое состояние урока",
  async ({ page }) => {
    const lessonPage = new LessonPage(page);
    await expect(
      lessonPage.lessonContent.or(lessonPage.lessonEmptyState),
    ).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId("acquaintance-view")).not.toBeVisible();
  },
);

When(
  "пользователь нажимает «Уже знаю» в показе",
  async ({ page, acqKnownCard }) => {
    const slide = page.getByTestId("acquaintance-slide");
    await slide.waitFor({ state: "visible", timeout: 15_000 });
    acqKnownCard.value = (await slide.getAttribute("data-card-id")) ?? null;
    await page.getByTestId("acquaintance-know-btn").click({ timeout: 5_000 });
  },
);

Then("отображается подтверждение «Уже знаю»", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-know-confirm")).toBeVisible();
});
