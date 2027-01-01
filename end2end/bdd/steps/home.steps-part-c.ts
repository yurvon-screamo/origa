// Part of `home.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, GrammarPage } from "../../pages";
import { chartLabelGeometry } from "./home.steps-part-a.ts";

Then("главная страница отображается", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.homePage).toBeVisible();
});

When("нажимает навигацию к грамматике", async ({ page }) => {
  const homePage = new HomePage(page);
  if (await homePage.bottomTabGrammar.isVisible().catch(() => false)) {
    await homePage.bottomTabGrammar.click();
  } else {
    await homePage.sidebarGrammar.click();
  }
});

Then("страница грамматики отображается", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await expect(grammarPage.grammarPage).toBeVisible({ timeout: 15_000 });
});

Then("отображается кнопка начала урока", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.lessonButton).toBeVisible();
});

When("нажимает кнопку начала урока", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.startLesson();
});

Then("отображается карточка прогресса JLPT", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.jlptProgress).toBeVisible();
});

Then("отображается призрачный прогресс", async ({ page }) => {
  await expect(
    page.getByTestId("home-jlpt-progress-progress-projected"),
  ).toBeVisible();
});

Then("пустое состояние графика сохраняет пояснение", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.statsAccordionToggle.click();
  await expect(homePage.accuracyChart).toBeVisible({ timeout: 15_000 });
  const geometry = await chartLabelGeometry(page);
  expect(geometry.charts.length, "два графика статистики").toBe(2);
  for (const chart of geometry.charts) {
    expect(chart.x).toEqual([]);
    expect(chart.y).toEqual([]);
    // The accuracy chart uses an SVG <text>; the activity chart renders a
    // plain muted <Text>. Both must explain the absence of data.
    expect(
      chart.emptyText ?? chart.text,
      "пустое состояние объясняет отсутствие данных",
    ).toMatch(/появится после первых повторений|нет данных/i);
  }
});
