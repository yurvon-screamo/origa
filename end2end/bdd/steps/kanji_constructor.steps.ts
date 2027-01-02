import { expect, type Page } from "@playwright/test";

import { Before, Given, When, Then } from "../fixtures";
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

/**
 * The tile a QWERTY key places, read the way the handler picks it: the
 * n-th enabled chip (0-based from `q`) whose strokes no earlier chip
 * repeats. A duplicate-stroke chip stays enabled on screen but is not an
 * option.
 */
async function nextPlacedTile(
  triad: LessonTriadPage,
  keyRow: number,
): Promise<number> {
  const index = await triad.constructorTiles.evaluateAll(
    (tiles, row: number) => {
      const seen: string[] = [];
      const free: number[] = [];
      tiles.forEach((tile, position: number) => {
        if ((tile as HTMLButtonElement).disabled) return;
        const strokes = JSON.stringify(
          [...tile.querySelectorAll("path")].map((path) =>
            path.getAttribute("d"),
          ),
        );
        if (!seen.includes(strokes)) {
          seen.push(strokes);
          free.push(position);
        }
      });
      return free[row] ?? -1;
    },
    keyRow,
  );
  expect(index, "the bank offers a tile for that key").toBeGreaterThanOrEqual(
    0,
  );
  return index;
}

/** Paths drawn by a bank tile: the strokes of the tile it shows. */
async function bankTileStrokes(
  triad: LessonTriadPage,
  tile: number,
): Promise<number> {
  return triad.constructorTiles.nth(tile)!.locator("path").count();
}

/**
 * Presses a key, then waits until the zone holds a tile (or gives it
 * back). The wait is on the state, never on the clock: on a slow CI a
 * fixed pause can end before the placement lands.
 */
async function pressAndWaitForPlacement(
  page: Page,
  triad: LessonTriadPage,
  key: string,
  zone: number,
  placed: boolean,
): Promise<void> {
  await page.keyboard.press(key);
  await expect
    .poll(async () => (await triad.constructorZonesPlaced())[zone], {
      message: `zone ${zone + 1} placed after «${key}»`,
    })
    .toBe(placed);
}

// The two counters belong to one scenario; a fresh scenario starts clean.
Before(() => {
  expectedStrokes = 0;
  secondZoneTile = null;
});

/** Strokes the canvas must draw: the sum over the tiles placed so far. */
let expectedStrokes = 0;

/** The tile zone 1 holds; `null` while the zone is empty. */
let secondZoneTile: number | null = null;

When("пользователь нажимает клавишу «1», затем «q»", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  await page.keyboard.press("1");
  const tile = await nextPlacedTile(triad, 0);
  await pressAndWaitForPlacement(page, triad, "q", 0, true);
  await expect(triad.constructorTiles.nth(tile)).toBeDisabled();
  expectedStrokes += await bankTileStrokes(triad, tile);
});

Then(
  "первая зона конструктора держит плитку и холст рисует ровно её штрихи",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    expect(await triad.constructorZonesPlaced()).toEqual([true, false, false]);
    await expect
      .poll(() => triad.constructorStrokeCount())
      .toBe(expectedStrokes);
  },
);

When("пользователь нажимает клавишу «2», затем «w»", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  await page.keyboard.press("2");
  const tile = await nextPlacedTile(triad, 1);
  await pressAndWaitForPlacement(page, triad, "w", 1, true);
  await expect(triad.constructorTiles.nth(tile)).toBeDisabled();
  secondZoneTile = tile;
  expectedStrokes += await bankTileStrokes(triad, tile);
});

Then(
  "первые две зоны конструктора держат плитки и холст рисует ровно их штрихи",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    expect(await triad.constructorZonesPlaced()).toEqual([true, true, false]);
    await expect
      .poll(() => triad.constructorStrokeCount())
      .toBe(expectedStrokes);
  },
);

When(
  "пользователь кликает по выбранной второй зоне конструктора",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    expect(secondZoneTile, "zone 2 holds a tile").not.toBeNull();
    expectedStrokes -= await bankTileStrokes(triad, secondZoneTile!);
    await triad.constructorZones.nth(1).click({ timeout: CARD_ACTION_TIMEOUT });
    await expect
      .poll(async () => (await triad.constructorZonesPlaced())[1], {
        message: "the zone gives its tile back",
      })
      .toBe(false);
  },
);

Then(
  "вторая зона конструктора пуста, а её плитка вернулась в банк",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    expect(await triad.constructorZonesPlaced()).toEqual([true, false, false]);
    await expect
      .poll(() => triad.constructorStrokeCount())
      .toBe(expectedStrokes);
    // The very tile that stood in zone 2 is offered again.
    await expect(triad.constructorTiles.nth(secondZoneTile!)).toBeEnabled();
  },
);

When("пользователь нажимает клавишу «q» и пробел", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  const tile = await nextPlacedTile(triad, 0);
  await pressAndWaitForPlacement(page, triad, "q", 1, true);
  await expect(triad.constructorTiles.nth(tile)).toBeDisabled();
  expectedStrokes += await bankTileStrokes(triad, tile);
  await page.keyboard.press(" ");
});

Then(
  "проверка конструктора пройдена: обе зоны снова держат плитки, у каждой зоны есть вердикт и кнопка проверки скрыта",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect(triad.constructorCheckBtn).toBeHidden();
    expect(await triad.constructorZonesPlaced()).toEqual([true, true, false]);
    const states = await triad.constructorZoneStates();
    expect(states).toHaveLength(3);
    for (const [index, state] of states.entries()) {
      expect(["correct", "wrong"], `zone ${index + 1} verdict`).toContain(
        state,
      );
    }
  },
);

/** The first offered reading: the review moves on, right or wrong. */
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
