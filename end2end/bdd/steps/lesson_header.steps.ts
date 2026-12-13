import { expect } from "@playwright/test";
import { Then } from "../fixtures";

// Геометрия полосы в показе: ячейка не уже 20px (номинал 24px),
// число ячеек равно размеру руки (aria-valuemax), рядом видна подпись
// положения показа (локализованный префикс strip_presentation и пара
// «число/число») — без неё полоса читается пустым прямоугольником
// (uwuwu#2249). Заливка в показе на первом слайде равна 0 по дизайну
// (presentation_fill) и здесь не меряется. Ячейку выведенной карты
// компонент рендерит нулевой (`w-0`): из замера ширины она исключена,
// иначе шаг после вывода карты дал бы ложную красноту.
Then("полоса руки показывает ширину ячеек и подпись", async ({ page }) => {
  const strip = page.getByTestId("acquaintance-strip");
  await expect(strip).toBeVisible({ timeout: 15_000 });
  // Подпись — видимый элемент, а не только текст в DOM: полоса
  // скроллится по горизонтали внутри шапки, и текст, унесённый за
  // край контейнера, для пользователя не существует (тестер, uwuwu#2249).
  const label = page.getByTestId("acquaintance-strip-label");
  await expect(label).toBeVisible({ timeout: 15_000 });
  await expect(label).toHaveText(/\d+\s*\/\s*\d+/);
  // Контролы шапки не выдавлены полосой за край вьюпорта: замер боксов,
  // потому что Playwright-visible считает и элемент за пределами кадра.
  for (const testId of [
    "lesson-back-btn",
    "lesson-mute-btn",
    "lesson-report-btn",
  ]) {
    await expect(page.getByTestId(testId)).toBeVisible({ timeout: 15_000 });
  }
  const measureBoxes = () =>
    page.evaluate(() => {
      const ids = [
        "lesson-header",
        "lesson-back-btn",
        "lesson-mute-btn",
        "lesson-report-btn",
        "acquaintance-strip-label",
      ];
      return ids.map((id) => {
        const element = document.querySelector(`[data-testid="${id}"]`);
        if (!element) {
          return {
            id,
            top: -1,
            bottom: -1,
            left: -1,
            right: -1,
            width: 0,
            height: 0,
            innerHeight: window.innerHeight,
            innerWidth: window.innerWidth,
          };
        }
        const rect = element.getBoundingClientRect();
        return {
          id,
          top: rect.top,
          bottom: rect.bottom,
          left: rect.left,
          right: rect.right,
          width: rect.width,
          height: rect.height,
          innerHeight: window.innerHeight,
          innerWidth: window.innerWidth,
        };
      });
    });
  const expectBoxesInsideViewport = async (phase: string) => {
    for (const box of await measureBoxes()) {
      expect(
        box.width > 0 &&
          box.height > 0 &&
          box.top >= 0 &&
          box.bottom <= box.innerHeight &&
          box.left >= 0 &&
          box.right <= box.innerWidth,
        `контрол шапки "${box.id}" внутри вьюпорта (${phase}): top=${box.top} bottom=${box.bottom}/${box.innerHeight} left=${box.left} right=${box.right}/${box.innerWidth} size=${box.width}x${box.height}`,
      ).toBe(true);
    }
  };
  await expectBoxesInsideViewport("старт показа");
  // Главный desktop-симптом uwuwu#2249 — шапка уезжает при скролле
  // высокой карточки. На старте показа боксы внутри кадра и без
  // липкости, поэтому пин обязан смотреть само поведение, а не
  // стартовую геометрию: computed-позиция шапки — sticky (прецедент
  // mobile_shell.steps), плюс повторный замер после скролла вниз,
  // когда страница вообще прокручивается.
  const headerPosition = await page
    .getByTestId("lesson-header")
    .evaluate((element) => getComputedStyle(element).position);
  expect(
    headerPosition,
    "шапка урока липкая, чтобы не уезжать при скролле карточки (uwuwu#2249)",
  ).toBe("sticky");
  const scrollable = await page.evaluate(
    () => document.documentElement.scrollHeight > window.innerHeight + 4,
  );
  if (scrollable) {
    await page.evaluate(() =>
      window.scrollTo(0, document.documentElement.scrollHeight),
    );
    await expectBoxesInsideViewport("после скролла вниз");
  }
  const geometry = await strip.evaluate((element) => {
    const divs = Array.from(element.querySelectorAll(":scope > div"));
    const cells = divs
      .filter((cell) => !cell.classList.contains("w-0"))
      .map((cell) => (cell as HTMLElement).clientWidth);
    return {
      all: divs.length,
      cells,
      total: Number(element.getAttribute("aria-valuemax") ?? "0"),
      text: (element.textContent ?? "").trim(),
    };
  });
  expect(geometry.all, `число ячеек полосы, total=${geometry.total}`).toBe(
    geometry.total,
  );
  for (const width of geometry.cells) {
    expect(width, "ширина ячейки полосы в показе").toBeGreaterThanOrEqual(20);
  }
  expect(geometry.text, "видимая подпись полосы в показе").toMatch(
    /\d+\s*\/\s*\d+/,
  );
});

// Обычный урок (не рука): после пройденной карточки заливка прогресса
// шире нуля и подпись счётчика непуста (uwuwu#2249). Новый testid на
// заливку не заводим — селектор по классу progress-fill-core.
Then("заливка обычного прогресса урока заполнена", async ({ page }) => {
  const fill = page.locator(".progress-fill-core").first();
  await expect(fill).toBeAttached({ timeout: 15_000 });
  const width = await fill.evaluate(
    (element) => (element as HTMLElement).clientWidth,
  );
  expect(width, "ширина заливки обычного прогресса").toBeGreaterThan(0);
  await expect(page.getByTestId("lesson-progress-text")).not.toBeEmpty();
});
