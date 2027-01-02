import { expect } from "@playwright/test";
import { When, Then } from "../fixtures";
import {
  answerTrainingForgot,
  answerTrainingRemember,
} from "../../helpers/lesson-training";

/**
 * uwuwu#3349 (US-1): «Не помню» снимает один успех текущей подфазы, а
 * не обнуляет шкалу. Extracted from lesson.steps.ts to keep that file
 * under the qlty complexity threshold (test-review Low).
 */

// Целевая карта берётся из текущего слайда тренировки; соседи на этих
// шагах получают «Не помню» с нуля и свою шкалу не меняют.

When(
  "пользователь отвечает в тренировке «Помню» по первой карте два раза",
  async ({ page, acqTargetCard }) => {
    const training = page.getByTestId("acquaintance-training");
    await training.waitFor({ state: "visible", timeout: 10_000 });
    acqTargetCard.value = (await training.getAttribute("data-card-id")) ?? null;
    for (let answered = 0; answered < 2; ) {
      const current = (await training.getAttribute("data-card-id")) ?? "";
      if (current !== acqTargetCard.value) {
        // Чужая карта: «Не помню» с нуля не меняет её шкалу.
        expect(await answerTrainingForgot(page)).toBe(true);
        continue;
      }
      const recorded = await answerTrainingRemember(page);
      expect(recorded, "ответ «Помню» по целевой карте не записался").toBe(
        true,
      );
      answered += 1;
      if (answered < 2) {
        await expect
          .poll(
            async () => (await training.getAttribute("data-card-id")) ?? "",
            {
              timeout: 10_000,
            },
          )
          .not.toBe(acqTargetCard.value ?? null);
      }
    }
  },
);

When(
  "пользователь отвечает в тренировке «Не помню» по первой карте",
  async ({ page, acqTargetCard }) => {
    const training = page.getByTestId("acquaintance-training");
    for (let i = 0; i < 20; i++) {
      const current = (await training.getAttribute("data-card-id")) ?? "";
      if (current === acqTargetCard.value) {
        expect(await answerTrainingForgot(page)).toBe(true);
        return;
      }
      // До целевой карты круг идёт по соседям: их шкалы в нуле.
      expect(await answerTrainingForgot(page)).toBe(true);
    }
    throw new Error("целевая карта не встретилась в круге за 20 ответов");
  },
);

Then("ровно одна ячейка полосы руки заполнена на треть", async ({ page }) => {
  // Заполнение ячейки — ширина внутренней плашки: 1 из 3 успехов ≈ 33 %.
  // Сброс в ноль (старое поведение) оставил бы все ячейки пустыми.
  await expect
    .poll(
      async () =>
        page.evaluate(() => {
          const cells = Array.from(
            document.querySelectorAll<HTMLElement>(
              '[data-testid="acquaintance-strip-fill"]',
            ),
          );
          const widths = cells.map((cell) =>
            Number.parseFloat(cell.style.width ?? "0"),
          );
          return {
            total: widths.length,
            third: widths.filter((w) => w > 30 && w < 36).length,
            filled: widths.filter((w) => w >= 1).length,
          };
        }),
      { timeout: 15_000, intervals: [100, 200, 400] },
    )
    .toEqual({ total: expect.any(Number), third: 1, filled: 1 });
});
