// Part of `home.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, GrammarPage } from "../../pages";
import {
  readStoredUser,
  seedTypicalUserState,
  writeStoredUser,
} from "../../shots/seed.ts";

Given(
  "у пользователя есть история повторений для графика",
  async ({ page }) => {
    // The accuracy and activity charts only draw labels when the profile has
    // ratings. Seed the same month of daily history the shots preset uses.
    const stored = await readStoredUser(page);
    await writeStoredUser(page, stored.key, seedTypicalUserState(stored.value));
    await page.reload({ waitUntil: "domcontentloaded" });
    await expect(page.getByTestId("home-page")).toBeVisible({
      timeout: 30_000,
    });
  },
);

export async function chartLabelGeometry(page: Page) {
  return page.evaluate(() => {
    const roots = [
      ...document.querySelectorAll<HTMLElement>(
        '[data-testid="home-accuracy-chart"], [data-testid="home-activity-chart"]',
      ),
    ];
    const boxes = (root: Element, testId: string) =>
      [
        ...root.querySelectorAll<SVGTextElement>(`[data-testid="${testId}"]`),
      ].map((el) => {
        const box = el.getBBox();
        const screen = el.getBoundingClientRect();
        return {
          left: box.x,
          top: box.y,
          right: box.x + box.width,
          bottom: box.y + box.height,
          text: el.textContent?.trim() ?? "",
          screenHeight: screen.height,
        };
      });
    const polylines = (root: Element) =>
      [...root.querySelectorAll<SVGPolylineElement>("polyline")].map((el) => {
        const box = el.getBBox();
        return {
          left: box.x,
          top: box.y,
          right: box.x + box.width,
          bottom: box.y + box.height,
        };
      });
    return {
      viewportWidth: document.documentElement.clientWidth,
      documentWidth: document.documentElement.scrollWidth,
      charts: roots.map((root) => {
        const svg = root.querySelector("svg");
        const viewBox = svg?.viewBox;
        return {
          testId: root.getAttribute("data-testid") ?? "",
          lines: polylines(root),
          x: boxes(root, "chart-x-label"),
          y: boxes(root, "chart-y-label"),
          emptyText:
            root
              .querySelector('[data-testid="chart-empty-text"]')
              ?.textContent?.trim() ?? null,
          text: root.textContent?.trim() ?? "",
          width: viewBox?.baseVal.width ?? 0,
          height: viewBox?.baseVal.height ?? 0,
        };
      }),
    };
  });
}

Then("подписи точности читаемы на мобильном и десктопе", async ({ page }) => {
  const homePage = new HomePage(page);
  // Градуировка отступов MultiLineChart (viewBox-единицы): верх 24, низ 48;
  // линия живёт во внутреннем прямоугольнике с запасом inset от краёв области.
  const paddingTop = 24;
  const paddingBottom = 48;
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
    for (const chart of geometry.charts) {
      expect(chart.x.length, "должны быть X-подписи").toBeGreaterThan(0);
      expect(chart.y.length, "должны быть Y-подписи").toBeGreaterThan(0);
      for (const box of [...chart.x, ...chart.y]) {
        expect(
          box.screenHeight,
          `высота глиф-бокса подписи «${box.text}» на ${size.width}px`,
        ).toBeGreaterThanOrEqual(8);
      }
      const labelHeight = chart.height - paddingTop - paddingBottom;
      const inset = Math.max(6, 0.05 * labelHeight);
      const innerTop = paddingTop + inset;
      const innerBottom = labelHeight + paddingTop - inset;
      for (const line of chart.lines) {
        expect(
          line.top,
          "линия ниже верхней границы области с запасом",
        ).toBeGreaterThanOrEqual(innerTop - 0.5);
        expect(
          line.bottom,
          "линия выше нижней границы области с запасом",
        ).toBeLessThanOrEqual(innerBottom + 0.5);
      }
    }
    const accuracy = geometry.charts.find(
      (chart) => chart.testId === "home-accuracy-chart",
    );
    expect(accuracy, "график точности присутствует").toBeTruthy();
    const values = accuracy!.y.map((box) => {
      expect(box.text.endsWith("%"), `подпись ${box.text} несёт %`).toBe(true);
      return Number.parseFloat(box.text);
    });
    expect(values.length, "несколько делений точности").toBeGreaterThan(1);
    const steps = values.map((value, index) =>
      index === 0 ? 0 : value - values[index - 1]!,
    );
    const firstStep = steps[1];
    for (const step of steps.slice(1)) {
      expect(step, "шаг между соседними делениями равен").toBeCloseTo(
        firstStep!,
        6,
      );
    }
    expect(firstStep, "шаг делений ненулевой").not.toBe(0);
  }
});
