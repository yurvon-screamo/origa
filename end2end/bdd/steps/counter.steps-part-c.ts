// Part of `counter.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect } from "@playwright/test";
import { When, Then, Given } from "../fixtures";
import { awaitHandVisible } from "../../helpers/lesson";
import { attachPageDiagnostics } from "./counter.steps-part-a.ts";

Then(
  "в показе руки знакомства появляется слайд счётного суффикса",
  async ({ page }) => {
    const diagnostics = attachPageDiagnostics(page, "presentation");
    try {
      await awaitHandVisible(page);
      const nextBtn = page.getByTestId("acquaintance-next-btn");
      const counterSlide = page.getByTestId("acquaintance-counter-slide");
      for (let i = 0; i < 20; i++) {
        if (await counterSlide.isVisible().catch(() => false)) return;
        await nextBtn.click({ timeout: 3_000 }).catch(() => null);
        // Показ мог закончиться тренировкой — слайд был пропущен.
        const training = await page
          .getByTestId("acquaintance-training")
          .waitFor({ state: "visible", timeout: 500 })
          .then(() => true)
          .catch(() => false);
        if (training) break;
      }
      await expect(counterSlide).toBeVisible({ timeout: 2_000 });
    } catch (err) {
      console.info(
        `[counter-diagnostics:presentation-failure]\n${diagnostics()}`,
      );
      throw err;
    }
  },
);

When("пользователь проходит пачку связок до конца", async ({ page }) => {
  await page.getByTestId("counter-bindings-card").waitFor({ timeout: 30_000 });
  await page.getByTestId("counter-binding-front").waitFor({ timeout: 10_000 });
  // Полный проход: Space раскрывает, «2» отвечает «Знаю». Последняя
  // связка (何) замораживается; advance сериализован после сейва —
  // потому ждём экран завершения терпеливо. Лишние нажатия недопустимы:
  // Space на экране завершения открывает следующий урок, поэтому после
  // каждого ответа ждём одну из двух целей — следующую связку или
  // экран завершения.
  // Граница цикла: 11 связок реестра (1..=10 + 何) + запас на лишние
  // нажатия. Если в пачку попадут beyond-ten формы — границу поднять.
  const complete = page.getByTestId("lesson-complete-screen");
  const front = page.getByTestId("counter-binding-front");
  for (let i = 0; i < 15; i++) {
    if (await complete.isVisible().catch(() => false)) {
      break;
    }
    await page.keyboard.press(" ");
    await page
      .getByTestId("counter-binding-answer")
      .waitFor({ timeout: 10_000 });
    await page.keyboard.press("2");
    // Сессия переходит к следующей связке (лицевая сторона снова на
    // экране) либо — после последней — урок уходит на экран завершения.
    await expect
      .poll(
        async () =>
          (await front.isVisible().catch(() => false)) ||
          (await complete.isVisible().catch(() => false)),
        { timeout: 15_000 },
      )
      .toBe(true);
  }
});
