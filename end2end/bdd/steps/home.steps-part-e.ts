// Part of `home.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, GrammarPage } from "../../pages";

Then("приветственная карточка содержит имя пользователя", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.welcomeCard).toBeVisible();
  const text = await homePage.welcomeCard.textContent();
  expect(text?.trim().length ?? 0).toBeGreaterThan(0);
});

Then("отображается нижняя панель навигации", async ({ page }) => {
  await expect(page.getByTestId("bottom-tab")).toBeVisible({ timeout: 10_000 });
});
