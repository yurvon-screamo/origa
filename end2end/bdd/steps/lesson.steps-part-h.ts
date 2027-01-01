// Part of `lesson.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";

When("пользователь отменяет подтверждение «Уже знаю»", async ({ page }) => {
  await page
    .getByTestId("acquaintance-know-confirm-cancel")
    .click({ timeout: 5_000 });
});

When("нажимает клавишу Пробел", async ({ page }) => {
  await page.keyboard.press(" ");
});

When("нажимает клавишу Пробел в тренировке", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-training")).toBeVisible({
    timeout: 10_000,
  });
  await page.keyboard.press(" ");
});

Then("отображается ответ тренировки", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-training-answer")).toBeVisible({
    timeout: 5_000,
  });
});
