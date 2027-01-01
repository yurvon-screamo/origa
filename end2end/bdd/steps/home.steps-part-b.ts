// Part of `home.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, GrammarPage } from "../../pages";
import { chartLabelGeometry } from "./home.steps-part-a.ts";
import type { ChartBox } from "./home.steps";

export function assertNoOverlaps(
  a: ChartBox[],
  b: ChartBox[],
  label: string,
  sameGroup = false,
) {
  for (const [index, first] of a.entries()) {
    for (const [otherIndex, second] of b.entries()) {
      if (sameGroup && otherIndex <= index) continue;
      const overlaps =
        first.left < second.right &&
        second.left < first.right &&
        first.top < second.bottom &&
        second.top < first.bottom;
      expect(overlaps, `${label}: ${first.left} × ${second.left}`).toBe(false);
    }
  }
}

When("пользователь открывает главную страницу", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.goto();
  await expect(homePage.homePage).toBeVisible({ timeout: 15_000 });
});

When("нажимает навигацию к словам", async ({ page }) => {
  const homePage = new HomePage(page);
  // Sidebar is hidden on mobile; bottom-tab is hidden on desktop. Pick the
  // one actually rendered for the current viewport.
  if (await homePage.bottomTabWords.isVisible().catch(() => false)) {
    await homePage.bottomTabWords.click();
  } else {
    await homePage.sidebarWords.click();
  }
});

Then(
  "подписи осей графика не пересекаются на мобильном и десктопе",
  async ({ page }) => {
    const homePage = new HomePage(page);
    for (const size of [
      { width: 390, height: 844 },
      { width: 1280, height: 800 },
    ]) {
      await page.setViewportSize(size);
      await homePage.goto();
      await expect(homePage.homePage).toBeVisible({ timeout: 15_000 });
      await homePage.statsAccordionToggle.click();
      await expect(homePage.accuracyChart).toBeVisible({ timeout: 15_000 });

      const geometry = await chartLabelGeometry(page);
      expect(geometry.charts.length, "два графика статистики").toBe(2);
      expect(
        geometry.documentWidth,
        "страница не расширяется за счёт подписей",
      ).toBe(geometry.viewportWidth);
      for (const chart of geometry.charts) {
        expect(
          chart.emptyText,
          "история есть — пустого состояния быть не должно",
        ).toBeNull();
        expect(chart.x.length, "должны быть X-подписи").toBeGreaterThan(0);
        expect(chart.y.length, "должны быть Y-подписи").toBeGreaterThan(0);
        for (const group of [chart.x, chart.y]) {
          for (const box of group) {
            expect(box.left).toBeGreaterThanOrEqual(0);
            expect(box.top).toBeGreaterThanOrEqual(0);
            expect(box.right).toBeLessThanOrEqual(chart.width);
            expect(box.bottom).toBeLessThanOrEqual(chart.height);
          }
          assertNoOverlaps(group, group, "подписи одной оси", true);
        }
        assertNoOverlaps(chart.x, chart.y, "подписи разных осей");
      }
    }
  },
);
