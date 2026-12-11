import { expect } from "@playwright/test";
import { When, Then } from "../fixtures";
import { LessonPage, WordsPage } from "../../pages";

/**
 * Steps for the diagnosed lesson empty state (deck exhaustion, daily
 * new-card limit, next-review forecast). See lesson_empty_state.feature.
 */

Then("отображается пустое состояние урока", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonLoading).toBeHidden({ timeout: 30_000 });
  await lessonPage.expectEmptyStateVisible();
});

Then("счётчик прогресса урока скрыт", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonProgressText).toBeHidden();
  await expect(page.getByTestId("acquaintance-strip")).toBeHidden();
});

// Short-state centering guard (uwuwu#2262): the empty-state card must be
// centered in the lesson-card area below the lesson header, not pinned to
// the top of a tall column.
Then("пустое состояние урока центрировано в карточке урока", async ({ page }) => {
  const m = await page.evaluate(() => {
    const root = document.querySelector('[data-testid="lesson-empty-state"]')!;
    const card = document.querySelector('[data-testid="lesson-card"]')!;
    const header = document.querySelector('[data-testid="lesson-header"]');
    let top = Number.POSITIVE_INFINITY;
    let bottom = Number.NEGATIVE_INFINITY;
    for (const child of Array.from(root.children)) {
      const r = child.getBoundingClientRect();
      top = Math.min(top, r.top);
      bottom = Math.max(bottom, r.bottom);
    }
    const areaTop = header
      ? header.getBoundingClientRect().bottom
      : card.getBoundingClientRect().top;
    const areaBottom = card.getBoundingClientRect().bottom;
    return {
      centerOffset: Math.abs((top + bottom) / 2 - (areaTop + areaBottom) / 2),
      width: window.innerWidth,
    };
  });
  const tolerance = m.width < 640 ? 32 : 48;
  expect(
    m.centerOffset,
    `empty state center offset ${m.centerOffset.toFixed(1)}px > ${tolerance}px tolerance`,
  ).toBeLessThanOrEqual(tolerance);
});

Then("отображается кнопка импорта наборов", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonEmptyImportBtn).toBeVisible();
});

Then("отображается кнопка увеличения нагрузки", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonEmptyProfileBtn).toBeVisible();
});

Then("отображается информация о ближайшем повторении", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonEmptyNextReview).toBeVisible();
});

When("нажимает кнопку импорта наборов из пустого урока", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await lessonPage.clickEmptyImportSets();
});

When(
  "нажимает кнопку увеличения нагрузки из пустого урока",
  async ({ page }) => {
    const lessonPage = new LessonPage(page);
    await lessonPage.clickEmptyIncreaseLoad();
  },
);

When(
  "пользователь добавил слова из текста {string}",
  async ({ page }, text: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    await wordsPage.openAddModal();
    await wordsPage.enterText(text);
    await wordsPage.analyzeText();
    // The analyzer pre-selects every detected word — keep them all.
    await wordsPage.addSelectedWords();
    await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  },
);
