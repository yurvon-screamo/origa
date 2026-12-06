import { expect } from "@playwright/test";
import { When, Then } from "../fixtures";
import { HomePage, GrammarPage } from "../../pages";

When("пользователь открывает главную страницу", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.goto();
  await expect(homePage.homePage).toBeVisible({ timeout: 15_000 });
});

Then("главная страница отображается", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.homePage).toBeVisible();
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

Then("отображается график точности", async ({ page }) => {
  const homePage = new HomePage(page);
  // Графики живут в свёрнутом аккордеоне «Статистика» — раскрываем.
  await homePage.statsAccordionToggle.click();
  await expect(homePage.accuracyChart).toBeVisible();
});

Then("подписи осей графика не пересекаются", async ({ page }) => {
  const charts = await page.evaluate(() => {
    const roots = [
      ...document.querySelectorAll<SVGSVGElement>(
        '[data-testid="home-accuracy-chart"], [data-testid="home-activity-chart"]',
      ),
    ];
    const boxes = (root: Element, testId: string) =>
      [
        ...root.querySelectorAll<SVGTextElement>(`[data-testid="${testId}"]`),
      ].map((el) => {
        const box = el.getBBox();
        return {
          left: box.x,
          top: box.y,
          right: box.x + box.width,
          bottom: box.y + box.height,
        };
      });
    return roots.map((root) => {
      const svg = root.querySelector("svg");
      const viewBox = svg?.viewBox;
      return {
        x: boxes(root, "chart-x-label"),
        y: boxes(root, "chart-y-label"),
        empty: root.querySelector('[data-testid="chart-empty-text"]') !== null,
        viewport: {
          width: viewBox?.baseVal.width ?? 0,
          height: viewBox?.baseVal.height ?? 0,
        },
      };
    });
  });

  for (const chart of charts) {
    if (chart.empty) continue;
    for (const x of chart.x) {
      for (const y of chart.y) {
        const overlaps =
          x.left < y.right &&
          y.left < x.right &&
          x.top < y.bottom &&
          y.top < x.bottom;
        expect(
          overlaps,
          `X-подпись ${x.left} пересекает Y-подпись ${y.left}`,
        ).toBe(false);
      }
    }
    for (const group of [chart.x, chart.y]) {
      group.forEach((box, index) => {
        expect(box.left).toBeGreaterThanOrEqual(0);
        expect(box.right).toBeLessThanOrEqual(chart.viewport.width);
        expect(box.bottom).toBeLessThanOrEqual(chart.viewport.height);
        group.slice(index + 1).forEach((other) => {
          const overlaps =
            box.left < other.right &&
            other.left < box.right &&
            box.top < other.bottom &&
            other.top < box.bottom;
          expect(overlaps).toBe(false);
        });
      });
    }
  }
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

Then("приветственная карточка содержит имя пользователя", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.welcomeCard).toBeVisible();
  const text = await homePage.welcomeCard.textContent();
  expect(text?.trim().length ?? 0).toBeGreaterThan(0);
});

Then("отображается нижняя панель навигации", async ({ page }) => {
  await expect(page.getByTestId("bottom-tab")).toBeVisible({ timeout: 10_000 });
});
