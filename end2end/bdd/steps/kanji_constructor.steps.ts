import { expect } from "@playwright/test";

import { Given, When, Then } from "../fixtures";
import { LessonPage } from "../../pages";
import { LessonTriadPage } from "../../pages/lesson-triad.page";
import { seedDueKanjiFor, reachKanjiQuiz } from "./kanji_triad.steps.ts";

/**
 * The kanji constructor by keyboard and the pair-only review (uwuwu
 * #3481): a digit selects a zone, the QWERTY row places the free tiles
 * of the bank in bank order, Space checks; a kanji cut into fewer than
 * two tiles (長, 本) gets no constructor step at all.
 */

const CARD_ACTION_TIMEOUT = 10_000;

/** Kanji cut into fewer than two tiles: no constructor step (US-2). */
const KANJI_WITHOUT_CONSTRUCTOR = ["長", "本"];

for (const kanji of KANJI_WITHOUT_CONSTRUCTOR) {
  Given(
    `у пользователя кандзи «${kanji}» ждёт повторения`,
    async ({ page }) => {
      await seedDueKanjiFor(page, kanji);
    },
  );
  When(`доходит до квиза значения кандзи «${kanji}»`, async ({ page }) => {
    await reachKanjiQuiz(page, kanji);
  });
}

/** Free tiles of the bank on screen: the tiles that are not disabled. */
async function freeBankTiles(triad: LessonTriadPage): Promise<number> {
  return triad.constructorTiles.evaluateAll(
    (tiles) =>
      tiles.filter((tile) => !(tile as HTMLButtonElement).disabled).length,
  );
}

When("пользователь нажимает клавиши «1», «q», «2», «w»", async ({ page }) => {
  for (const key of ["1", "q", "2", "w"]) {
    await page.keyboard.press(key);
    await page.waitForTimeout(150);
  }
});

Then(
  "первые две зоны конструктора держат плитки и холст рисует их штрихи",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect
      .poll(() => triad.constructorZonesPlaced())
      .toEqual([true, true, false]);
    expect(await triad.constructorStrokeCount()).toBeGreaterThan(0);
    expect(await freeBankTiles(triad)).toBe(6);
  },
);

When(
  "пользователь кликает по выбранной второй зоне конструктора",
  async ({ page }) => {
    await new LessonTriadPage(page).constructorZones
      .nth(1)
      .click({ timeout: CARD_ACTION_TIMEOUT });
  },
);

Then(
  "вторая зона конструктора пуста, а её плитка вернулась в банк",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect
      .poll(() => triad.constructorZonesPlaced())
      .toEqual([true, false, false]);
    expect(await freeBankTiles(triad)).toBe(7);
  },
);

When("пользователь нажимает клавишу «q» и пробел", async ({ page }) => {
  await page.keyboard.press("q");
  await page.waitForTimeout(150);
  await page.keyboard.press(" ");
});

Then(
  "проверка конструктора пройдена: у каждой зоны есть вердикт и кнопка проверки скрыта",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect(triad.constructorCheckBtn).toBeHidden();
    const states = await triad.constructorZoneStates();
    expect(states).toHaveLength(3);
    for (const [index, state] of states.entries()) {
      expect(["correct", "wrong"], `zone ${index + 1} verdict`).toContain(
        state,
      );
    }
    expect(await triad.constructorStrokeCount()).toBeGreaterThan(0);
  },
);

When("пользователь выбирает первый вариант в квизе", async ({ page }) => {
  await page
    .getByTestId(/^quiz-option-\d+$/)
    .first()
    .click({
      timeout: CARD_ACTION_TIMEOUT,
    });
});

Then("урок завершён без конструктора кандзи", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.completeScreen).toBeVisible({
    timeout: 30_000,
  });
  await expect(triad.constructorBank).toBeHidden();
  await expect(triad.constructorCanvas).toHaveCount(0);
});
