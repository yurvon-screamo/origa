// Part of `counter.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect } from "@playwright/test";
import { When, Then, Given } from "../fixtures";
import {
  countReviewedCounterBindings,
  readPersistedUser,
  reviewedCounterBindingNumbers,
} from "../../helpers/indexeddb";

Then("слайд счётного суффикса несёт таблицу чтений", async ({ page }) => {
  await expect(
    page.getByTestId("acquaintance-counter-slide-table"),
  ).toBeVisible();
  // 本-фикстура датасета: 1..=10 + 何 — ровно 11 строк, таблица скроллится.
  // Верхняя граница обязательна: лишняя строка — регрессия контракта.
  const rows = page
    .getByTestId("acquaintance-counter-slide-table")
    .locator("> div");
  expect(await rows.count(), "таблица чтений 本: ровно 11 строк").toBe(11);
});

Then(
  "в уроке показывается пачка связок счётного суффикса",
  async ({ page }) => {
    await page
      .getByTestId("counter-bindings-card")
      .waitFor({ timeout: 30_000 });
    await page
      .getByTestId("counter-binding-front")
      .waitFor({ timeout: 10_000 });
  },
);

When(
  "пользователь раскрывает таблицу чтений на ответе связки",
  async ({ page }) => {
    await page.keyboard.press(" ");
    await page
      .getByTestId("counter-binding-answer")
      .waitFor({ timeout: 10_000 });
    // Таблица свёрнута по умолчанию (expand/collapse-паттерн объёмных
    // ответов): проверяем скрытость, раскрываем, после — обратный сворот.
    await expect(page.getByTestId("counter-binding-mutations")).toHaveCount(0);
    await page.getByTestId("counter-binding-mutations-toggle").click();
    const table = page.getByTestId("counter-binding-mutations-table");
    await table.waitFor({ timeout: 10_000 });
    // Строки двух testid: обычная и акцентная (отвеченная) строка.
    const rows = table.locator(
      '[data-testid="counter-mutations-row"], [data-testid="counter-readings-row-answered"]',
    );
    expect(await rows.count(), "таблица связки: ровно 11 строк реестра").toBe(
      11,
    );
    // Акцент отвеченной строки — data-атрибут (независим от стилей):
    // подсвечена ровно одна строка текущей связки.
    const highlighted = table.getByTestId("counter-readings-row-answered");
    expect(
      await highlighted.count(),
      "the answered row must be accented exactly once",
    ).toBe(1);
    // Обратный сворот прячет таблицу.
    await page.getByTestId("counter-binding-mutations-toggle").click();
    await expect(page.getByTestId("counter-binding-mutations")).toHaveCount(0);
  },
);

Then(
  "пройдено равно числу карт урока {string}",
  async ({ page }, count: string) => {
    const stats = page.getByTestId("lesson-complete-stats");
    await stats.waitFor({ timeout: 20_000 });
    await expect(stats).toContainText(count, { timeout: 10_000 });
  },
);

When("пользователь раскрывает ответ связки", async ({ page }) => {
  await page.getByTestId("counter-bindings-card").waitFor({ timeout: 30_000 });
  await page.getByTestId("counter-binding-front").waitFor({ timeout: 10_000 });
  await page.keyboard.press(" ");
  await page.getByTestId("counter-binding-answer").waitFor({ timeout: 10_000 });
});

Then("на ответе связки показывается чтение из реестра", async ({ page }) => {
  // Ответ — ЧТЕНИЕ каной из реестра как главный текст (юзер-репорт:
  // фуригану не хочу, хочу только чтение вместо «цифра×кандзи»; чтение
  // цельное, не по кускам: 1日 = ついたち, а не いち+にち).
  const rt = page.getByTestId("counter-binding-answer-reading");
  await rt.waitFor({ timeout: 10_000 });
  const reading = ((await rt.textContent()) ?? "").trim();
  expect(reading.length).toBeGreaterThan(0);
  // Чтение каной (хирагана) — из реестра счётных суффиксов.
  expect(reading).toMatch(/[\u3040-\u309f]/);
  // Никакой ruby-фуриганы на карточке.
  await expect(page.locator("rt")).toHaveCount(0);
  await expect(page.locator(".furigana-ruby")).toHaveCount(0);
});

Then("на ответе связки есть кнопка озвучки", async ({ page }) => {
  await page
    .getByTestId("counter-binding-audio-btn")
    .waitFor({ timeout: 10_000 });
});

Then("урок завершается экраном прохождения", async ({ page }) => {
  await page.getByTestId("lesson-complete-screen").waitFor({ timeout: 20_000 });
});

Then("отвеченная связка больше не показывается в пачке", async ({ page }) => {
  await page.getByTestId("counter-bindings-card").waitFor({ timeout: 30_000 });
  await page.getByTestId("counter-binding-front").waitFor({ timeout: 10_000 });
  // Порядок пачки случайный, а window не переживает перезагрузку
  // (следующий шаг делает goto) — источник истины: связки с памятью в
  // IDB (оценённая связка получила current_state).
  const rated = reviewedCounterBindingNumbers(await readPersistedUser(page));
  expect(rated.length, "должна быть ровно одна оценённая связка").toBe(1);
  await expect
    .poll(
      async () =>
        page
          .getByTestId("counter-binding-front")
          .locator("span")
          .first()
          .textContent(),
      { timeout: 15_000 },
    )
    .not.toBe(String(rated[0]));
  // Общий счётчик: пачка — одна карта (uwuwu#2995), на первой связке
  // закрытых карт урока ноль.
  const progress = await page.getByTestId("lesson-progress-text").textContent();
  expect(progress).toMatch(/^0\/1( |$)/);
});
