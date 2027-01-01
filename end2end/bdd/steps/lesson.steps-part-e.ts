// Part of `lesson.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, LessonPage, WordsPage } from "../../pages";

When(
  "пользователь добавил слово из текста {string}",
  async ({ page }, text: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    await wordsPage.openAddModal();
    await wordsPage.enterText(text);
    await wordsPage.analyzeText();
    await wordsPage.selectFirstWord();
    await wordsPage.addSelectedWords();
    await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  },
);

When("пользователь начинает урок", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.goto();
  await homePage.startLesson();
});

When(
  "пользователь добавил все слова из текста {string}",
  async ({ page }, text: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    await wordsPage.openAddModal();
    await wordsPage.enterText(text);
    await wordsPage.analyzeText();
    // analyze_text() pre-selects every token — add them all as-is.
    await wordsPage.addSelectedWords();
    await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  },
);

Then("фронт тренировки показывает перевод", async ({ page }) => {
  const front = page.getByTestId("acquaintance-training-front");
  await front.waitFor({ state: "visible", timeout: 10_000 });
  const text = (await front.textContent()) ?? "";
  expect(
    text,
    "фронт рус→яп показывает перевод — без японских символов",
  ).not.toMatch(/[\u3040-\u30ff\u4e00-\u9faf]/);
});

Then(
  "модалка закрыта и карта остаётся в руке",
  async ({ page, acqKnownCard }) => {
    await expect(
      page.getByTestId("acquaintance-know-confirm"),
    ).not.toBeVisible();
    const slide = page.getByTestId("acquaintance-slide");
    await expect(slide).toBeVisible();
    // Усиление сверх исходного спека: отменённое «Уже знаю» не должно
    // даже менять слот слайда — это та же карта, что была до клика.
    await expect
      .poll(async () => (await slide.getAttribute("data-card-id")) ?? "", {
        timeout: 5_000,
        intervals: [100, 200, 400],
      })
      .toBe(acqKnownCard.value ?? "");
    await expect(page.getByTestId("acquaintance-view")).toBeVisible();
  },
);

Then(
  "последняя карта круга не открывает следующий",
  async ({ acqTrainingLog }) => {
    const all = [...acqTrainingLog];
    const cards = Array.from(new Set(all));
    const size = cards.length;
    expect(size).toBeGreaterThan(1);
    // Стыки кругов: последняя позиция круга N и первая круга N+1.
    for (let seam = size; seam + 1 < all.length; seam += size) {
      expect(
        all[seam] !== all[seam + 1],
        `стык после позиции ${seam + 1}: карта не должна идти дважды подряд`,
      ).toBe(true);
    }
  },
);

Then("полоса руки показывает одну закрытую карту", async ({ page }) => {
  // aria-valuenow считает ячейки с заполнением текущей подфазы >= 3 —
  // ровно условие заморозки/переоткрытия карты.
  await expect
    .poll(
      async () =>
        Number(
          (await page
            .getByTestId("acquaintance-strip")
            .getAttribute("aria-valuenow")) ?? "-1",
        ),
      { timeout: 15_000, intervals: [100, 200, 400] },
    )
    .toBe(1);
});

Then("полоса руки не показывает закрытых карт", async ({ page }) => {
  await expect
    .poll(
      async () =>
        Number(
          (await page
            .getByTestId("acquaintance-strip")
            .getAttribute("aria-valuenow")) ?? "-1",
        ),
      { timeout: 15_000, intervals: [100, 200, 400] },
    )
    .toBe(0);
});
