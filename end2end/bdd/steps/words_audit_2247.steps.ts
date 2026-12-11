import { expect } from "@playwright/test";
import { When, Then } from "../fixtures";
import { WordsPage } from "../../pages";

/**
 * Audit uwuwu#2247 (task #2264): the add-words drawer and the word detail
 * carry five visible defects — a broken upload icon, a frameless
 * «ЗАПИСАТЬ» start button, an offset «ОТМЕНА», mobile-hidden word-detail
 * scales/actions and a centred example translation. These steps pin the
 * painted-box / alignment behaviour the audit demands; the bbox-edge
 * steps are named guards (green before and after the fix — the box was
 * always on the grid, only its paint was missing).
 */

When(
  "пользователь вводит текст {string} в поле анализа",
  async ({ page }, text: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.enterText(text);
  },
);

When("открывает деталь слова напрямую", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.openWordDetailDirect("あさ");
});

When("открывает деталь первого слова", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.openFirstWordDetail();
});

Then(
  "кнопка «ЗАПИСАТЬ» имеет непрозрачный фон или видимую границу",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectBoxedButton(
      wordsPage.longRecordStartBtn,
      "кнопка записи",
    );
  },
);

Then(
  "левый край кнопки записи совпадает с левым краем зоны загрузки аудио",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectLeftEdgeAligned(
      wordsPage.longRecordStartBtn,
      wordsPage.audioDropZone,
      "кнопка записи",
    );
  },
);

Then(
  "кнопка отмены имеет непрозрачный фон или видимую границу",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectBoxedButton(wordsPage.drawerCancelBtn, "ОТМЕНА");
  },
);

Then(
  "левый край кнопки отмены совпадает с левым краем первого результата",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectLeftEdgeAligned(
      wordsPage.drawerCancelBtn,
      wordsPage.analyzedWordItems.first(),
      "ОТМЕНА",
    );
  },
);

Then(
  "кнопка анализа при пустом вводе имеет непрозрачную заливку не ниже 0.65",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectAnalyzeOpacityAtLeast(0.65);
  },
);

Then("кнопка анализа активна при заполненном вводе", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.drawerAnalyzeBtn).toBeEnabled({ timeout: 5000 });
  const opacity = await wordsPage.drawerAnalyzeBtn.evaluate((el) =>
    Number(getComputedStyle(el).opacity),
  );
  expect(opacity).toBe(1);
});

Then(
  "шкалы и действия детали слова видны на мобильной ширине",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectMobileDetailActionsVisible();
  },
);

Then(
  "шкалы и действия детали слова видны на десктопной ширине",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectMobileDetailActionsVisible();
  },
);

When("пользователь расширяет окно до границы 1024px", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
});

Then(
  "шкалы и действия детали слова видны на границе 1024px",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectMobileDetailActionsVisible();
  },
);

Then("перевод карточки примера выровнен влево", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.expectExampleTranslationLeftAligned();
});
