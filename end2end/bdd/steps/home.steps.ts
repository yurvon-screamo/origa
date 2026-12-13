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

interface ChartBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

async function chartLabelGeometry(page: Page) {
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

function assertNoOverlaps(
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

When("нажимает переключатель «Подробнее» прогресса JLPT", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.jlptDetailsToggle.click();
});

async function jlptArrowTransform(page: Page): Promise<string> {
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
