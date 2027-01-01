// Part of `home.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, GrammarPage } from "../../pages";

Then("отображается график точности", async ({ page }) => {
  const homePage = new HomePage(page);
  // Графики живут в свёрнутом аккордеоне «Статистика» — раскрываем.
  await homePage.statsAccordionToggle.click();
  await expect(homePage.accuracyChart).toBeVisible();
});

When("нажимает переключатель «Подробнее» прогресса JLPT", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.jlptDetailsToggle.click();
});

export async function jlptArrowTransform(page: Page): Promise<string> {
  const homePage = new HomePage(page);
  return homePage.jlptDetailsArrow.evaluate(
    (el) => getComputedStyle(el).transform,
  );
}

Then("стрелка «Подробнее» повёрнута вверх", async ({ page }) => {
  // transition-transform анимирует поворот — ждём конечную матрицу 180°.
  await expect
    .poll(() => jlptArrowTransform(page), { timeout: 10_000 })
    .toContain("matrix(-1");
});

Then("стрелка «Подробнее» повёрнута вниз", async ({ page }) => {
  await expect
    .poll(() => jlptArrowTransform(page), { timeout: 10_000 })
    .toContain("matrix(1, 0, 0, 1");
});

Then("отображается недавняя активность", async ({ page }) => {
  await expect(page.getByTestId("home-recent-study")).toBeVisible({
    timeout: 10_000,
  });
});

Then("отображается приветственная карточка", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.welcomeCard).toBeVisible();
});

When("раскрывает детали прогресса JLPT", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.jlptProgress.click();
});

Then("отображаются категории прогресса", async ({ page }) => {
  await expect(page.getByTestId(/jlpt.*categor/)).toBeVisible({
    timeout: 5_000,
  });
});
