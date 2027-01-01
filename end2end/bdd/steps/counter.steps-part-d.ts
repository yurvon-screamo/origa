// Part of `counter.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect } from "@playwright/test";
import { When, Then, Given } from "../fixtures";
import {
  countReviewedCounterBindings,
  readPersistedUser,
  reviewedCounterBindingNumbers,
} from "../../helpers/indexeddb";
import { attachPageDiagnostics } from "./counter.steps-part-a.ts";

When("пользователь открывает урок напрямую", async ({ page }) => {
  // Транзит /words → /home редиректит в wizard (app-level, KNOWN_FIXME):
  // страница /lesson сама собирает руку, поэтому входим напрямую.
  const diagnostics = attachPageDiagnostics(page, "direct-lesson");
  try {
    await page.goto("/lesson");
    await page.waitForLoadState("domcontentloaded");
  } catch (err) {
    console.info(
      `[counter-diagnostics:direct-lesson-failure] url=${page.url()}\n${diagnostics()}`,
    );
    throw err;
  }
});

When("пользователь начинает урок со счётными суффиксами", async ({ page }) => {
  const diagnostics = attachPageDiagnostics(page, "start-lesson");
  try {
    const homePage = new (await import("../../pages")).HomePage(page);
    await homePage.goto();
    await homePage.startLesson();
  } catch (err) {
    console.info(
      `[counter-diagnostics:start-lesson-failure] url=${page.url()}\n${diagnostics()}`,
    );
    throw err;
  }
});

Then(
  "в тренировке руки счётный суффикс спрашивается знаком",
  async ({ page }) => {
    const training = page.getByTestId("acquaintance-training");
    await training.waitFor({ state: "visible", timeout: 15_000 });
    // Ищем фронт-знак счётного суффикса среди показанных фронтов.
    // Рука может перемешивать карты — пролистываем виток ответами
    // «Не помню» (сброс не ломает инвариант: фронт счётчика — знак).
    const front = page.getByTestId("acquaintance-training-front");
    let found = false;
    for (let i = 0; i < 14 && !found; i++) {
      found = await front
        .getByText("本", { exact: true })
        .first()
        .isVisible()
        .catch(() => false);
      if (found) break;
      const answer = page.getByTestId("acquaintance-reveal-btn");
      await answer.click({ timeout: 2_000 }).catch(() => null);
      const forgot = page.getByTestId("acquaintance-rating-dont-know");
      await forgot.click({ timeout: 2_000 }).catch(() => null);
    }
    expect(found, "счётный суффикс не встретился в тренировке").toBe(true);
  },
);

Then("пачка переходит к следующей цифре", async ({ page }) => {
  // Общий счётчик пачку не шагает (одна карта, uwuwu#2995): следующая
  // связка видна по лицевой стороне — цифра отличается от отвеченной.
  // Отвеченная связка читается из хранилища: порядок связок задаёт
  // реестр, конкретного числа ждать нельзя.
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
});

Then("счётчик урока считает пачку одной картой", async ({ page }) => {
  await expect
    .poll(async () => page.getByTestId("lesson-progress-text").textContent(), {
      timeout: 15_000,
    })
    .toMatch(/\/1$/);
});
