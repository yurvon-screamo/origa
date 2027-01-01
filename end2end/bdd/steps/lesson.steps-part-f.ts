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
import { rewriteSeededWord } from "./lesson.steps-part-d.ts";

When("пользователь проходит руку знакомства", async ({ page }) => {
  const handSeen = await completeAcquaintanceHandIfPresent(page);
  expect(handSeen, "рука знакомства должна быть показана").toBe(true);
});

When("пользователь проходит показ руки знакомства", async ({ page }) => {
  const view = page.getByTestId("acquaintance-view");
  await expect(view).toBeVisible({ timeout: 15_000 });
  await runAcquaintancePresentation(page);
});

Then("отображаются кнопки оценки тренировки", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-rating-dont-know")).toBeVisible();
  await expect(page.getByTestId("acquaintance-rating-remember")).toBeVisible();
});

Given("в карточке слова длинное японское слово", async ({ page }) => {
  await rewriteSeededWord(page, "国際オリンピック委員会");
});

Given("в карточке слова однотокенное длинное слово", async ({ page }) => {
  // The tester fail word (uwuwu#3104): one token, so no wrap opportunity
  // at display size — only the stepped-down headline keeps it on the card.
  await rewriteSeededWord(page, "朝鮮民主主義人民共和国");
});

Then("отображается рука знакомства с карточкой", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-view")).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.getByTestId("acquaintance-phase-tag")).toContainText(
    /ACQUAINTANCE|ЗНАКОМСТВО/i,
  );
});

Then("полоса руки находится в хедере урока", async ({ page }) => {
  // Полоса занимает слот LessonProgress в общем хедере (header.rs):
  // прогресс не съедает полезную высоту карточки знакомства.
  const header = page.getByTestId("lesson-header");
  await expect(header).toBeVisible({ timeout: 15_000 });
  await expect(header.getByTestId("acquaintance-strip")).toBeVisible();
});

Then("отображается полоса прогресса руки", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-strip")).toBeVisible({
    timeout: 15_000,
  });
});

When("нажимает кнопку возврата с урока", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await lessonPage.clickBack();
});

When("нажимает кнопку звука", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await lessonPage.toggleMute();
});
