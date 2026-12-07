import { expect } from "@playwright/test";

import { test, Then } from "../fixtures";
import {
  brokenKinsokuLines,
  countSplitWords,
  measureCellLines,
  measureWordLines,
} from "../../helpers/kinsoku.ts";

/** Optional live frame of the measured surface, for the test report. */
async function evidence(page: import("@playwright/test").Page, name: string) {
  const dir = process.env.T1938_SHOT_DIR;
  if (dir) {
    await page
      .screenshot({ path: `${dir}/${name}.png`, fullPage: true })
      .catch(() => undefined);
  }
}

interface ButtonLabel {
  id: string;
  text: string;
  clipped: boolean;
  glyphsOutsideButton: number;
  buttonOverflows: boolean;
}

/** Completion buttons: measure the real glyphs, not only scrollWidth. */
async function completionLabels(page: import("@playwright/test").Page) {
  return page.evaluate(() => {
    const ids = ["lesson-next-btn", "lesson-home-btn"];
    const missing: string[] = [];
    const labels: ButtonLabel[] = [];
    for (const id of ids) {
      const button = document.querySelector<HTMLElement>(
        `[data-testid="${id}"]`,
      );
      // The label span carries no testid; .btn-text is the only marker.
      const text = button?.querySelector<HTMLElement>(".btn-text") ?? null;
      if (!button || !text) {
        missing.push(id);
        continue;
      }
      const range = document.createRange();
      range.selectNodeContents(text);
      const buttonBox = button.getBoundingClientRect();
      const outside = [...range.getClientRects()].filter(
        (rect) =>
          rect.right > buttonBox.right + 0.5 ||
          rect.left < buttonBox.left - 0.5 ||
          rect.top < buttonBox.top - 0.5 ||
          rect.bottom > buttonBox.bottom + 0.5,
      ).length;
      labels.push({
        id,
        text: (text.textContent ?? "").trim(),
        clipped: text.scrollWidth > text.clientWidth + 1,
        glyphsOutsideButton: outside,
        buttonOverflows: button.scrollWidth > button.clientWidth + 1,
      });
    }
    return { missing, labels };
  });
}

Then("подписи кнопок завершения урока не обрезаются", async ({ page }) => {
  const { missing, labels } = await completionLabels(page);
  await test.info().attach("lesson-complete-labels", {
    body: JSON.stringify(labels),
    contentType: "application/json",
  });
  await evidence(page, `lesson-complete-labels-${page.viewportSize()?.width}`);
  expect(missing, "обе кнопки завершения на экране").toEqual([]);
  expect(labels.length, " измерены обе подписи").toBe(2);
  expect(
    // A Ghost button can be wider than its .btn-text span: scrollWidth of
    // the span alone flags a correct 320px label. The real defect is glyphs
    // outside the button, or a label that overflows the button itself.
    labels.filter(
      (label) => label.glyphsOutsideButton > 0 || label.buttonOverflows,
    ),
    `подписи завершения обрезаны: ${JSON.stringify(labels)}`,
  ).toEqual([]);
});

Then("подсказка кнопки повтора практики локализована", async ({ page }) => {
  const hint = page
    .getByTestId("grammar-practice-again-btn")
    .locator(".kbd-hint");
  await expect(hint, "кнопка повтора видна после практики").toBeVisible({
    timeout: 10_000,
  });
  await expect(hint, "подсказка повтора берётся из локали").toHaveText(
    "[Пробел]",
  );
});

interface LessonTable {
  scope: string;
  hasScrollWrapper: boolean;
  tableWidth: number;
  wrapperWidth: number | null;
  wrapperScrollWidth: number | null;
  cardWidth: number;
  overflowsCard: boolean;
  documentWidth: number;
  viewportWidth: number;
  splitWords: number;
  kinsoku: string[];
}

async function lessonTables(
  page: import("@playwright/test").Page,
  scope: string,
) {
  return page.evaluate((scope) => {
    const root = document.querySelector<HTMLElement>(
      `[data-testid="${scope}"]`,
    );
    if (!root) return [];
    const card = root.getBoundingClientRect();
    return [...root.querySelectorAll("table")].map((table) => {
      let wrapper: HTMLElement | null = table.parentElement;
      while (
        wrapper &&
        !wrapper.parentElement?.classList.contains("markdown-table-scroll")
      ) {
        wrapper = wrapper.parentElement;
      }
      const box = (wrapper ?? table).getBoundingClientRect();
      return {
        scope,
        hasScrollWrapper: wrapper !== null,
        tableWidth: Math.round(table.getBoundingClientRect().width),
        wrapperWidth: wrapper ? wrapper.clientWidth : null,
        wrapperScrollWidth: wrapper ? wrapper.scrollWidth : null,
        cardWidth: Math.round(card.width),
        overflowsCard: box.right > card.right + 1 || box.left < card.left - 1,
        documentWidth: document.documentElement.scrollWidth,
        viewportWidth: document.documentElement.clientWidth,
      } satisfies Omit<LessonTable, "splitWords" | "kinsoku">;
    });
  }, scope);
}

Then(
  "таблица слайдов грамматики урока не выходит за карточку",
  async ({ page }) => {
    const slide = page.getByTestId("acquaintance-grammar-slide");
    const details = page.getByTestId("acquaintance-grammar-details");
    const next = page.getByTestId("acquaintance-next-btn");
    const reveal = page.getByTestId("acquaintance-reveal-btn");
    const done = page
      .getByTestId("acquaintance-completed")
      .or(page.getByTestId("lesson-complete-screen"));
    const seen: string[] = [];
    const found: LessonTable[] = [];
    const surfaces: string[] = [];

    for (let i = 0; i < 60 && surfaces.length < 2; i++) {
      if (await done.isVisible().catch(() => false)) break;
      for (const [id, root] of [
        ["presentation", slide],
        ["details", details],
      ] as const) {
        if (seen.includes(id) || !(await root.isVisible().catch(() => false))) {
          continue;
        }
        // The corpus loads asynchronously; a visible card without a table
        // is not the measured surface yet.
        const table = root.locator("table").first();
        if ((await root.locator("table").count()) === 0 && id === "details") {
          await root
            .locator("button")
            .first()
            .click({ timeout: 2_000 })
            .catch(() => undefined);
        }
        // The corpus loads asynchronously. Wait for the table itself, not
        // for a fixed pause, before deciding the surface has no table.
        await table
          .waitFor({ state: "visible", timeout: 8_000 })
          .then(() => true)
          .catch(() => false);
        console.log(
          `T1938 surface ${id}: tables=${await root.locator("table").count()} visible=${await table
            .isVisible()
            .catch(() => false)}`,
        );
        if (!(await table.isVisible().catch(() => false))) continue;
        const scopeId = (await root.getAttribute("data-testid")) ?? id;
        seen.push(id);
        surfaces.push(scopeId);
        // Measure while the surface is mounted: after the walk moves on,
        // the earlier slide is detached and its locator can no longer run.
        const { lines } = await measureCellLines(root);
        const splitWords = await countSplitWords(root);
        const kinsoku = brokenKinsokuLines(lines);
        for (const table of await lessonTables(page, scopeId)) {
          found.push({ ...table, splitWords, kinsoku });
        }
        break;
      }
      if (surfaces.length >= 2) break;
      if (await reveal.isVisible().catch(() => false)) {
        await reveal.click({ timeout: 2_000 }).catch(() => undefined);
        continue;
      }
      await next.click({ timeout: 2_000 }).catch(() => undefined);
      await page.waitForTimeout(500);
    }

    console.log(`T1938 tables ${JSON.stringify({ seen, found })}`);
    await test.info().attach("lesson-grammar-tables", {
      body: JSON.stringify({ seen, found }),
      contentType: "application/json",
    });
    await evidence(page, "lesson-grammar-tables-390");
    expect(seen, `слайд показа и детали: ${JSON.stringify(seen)}`).toEqual(
      expect.arrayContaining(["presentation", "details"]),
    );
    expect(found.length, "таблицы на обоих слайдах").toBeGreaterThan(0);
    expect(
      found.filter((table) => !table.hasScrollWrapper),
      "таблица обёрнута в контейнер прокрутки",
    ).toEqual([]);
    expect(
      found.filter((table) => table.overflowsCard),
      "таблица внутри карточки",
    ).toEqual([]);
    expect(
      found.filter((table) => table.documentWidth > table.viewportWidth),
      "страница не расширяется таблицей",
    ).toEqual([]);
    expect(
      found.filter((table) => table.splitWords > 0),
      "русские слова в таблице целы",
    ).toEqual([]);
    expect(
      found.filter((table) => table.kinsoku.length > 0),
      "малая кана не начинает строку",
    ).toEqual([]);
  },
);

interface TrainingSide {
  id: string;
  word: string;
  breaks: string[];
  ok: boolean;
}

async function measureTrainingSide(
  page: import("@playwright/test").Page,
  id: string,
): Promise<TrainingSide | null> {
  const container = page.getByTestId(id);
  if (!(await container.isVisible().catch(() => false))) return null;
  // Raw selector by sanction: the large word paragraph has no testid.
  const word = container.locator("p.font-serif.text-5xl").first();
  if (!(await word.isVisible().catch(() => false))) return null;
  const geometry = await measureWordLines(word);
  return {
    id,
    word: (await word.textContent())?.replace(/\([^)]*\)/g, "") ?? "",
    breaks: brokenKinsokuLines(geometry.lines),
    ok: geometry.lines.every(
      (line) =>
        line.left >= geometry.container.left - 2 &&
        line.right <= geometry.container.right + 2,
    ),
  };
}

Then(
  "крупное слово в тренировке переносится по правилам kinsoku",
  async ({ page }) => {
    const slide = page.getByTestId("acquaintance-word-slide");
    const training = page.getByTestId("acquaintance-training");
    const next = page.getByTestId("acquaintance-next-btn");
    const reveal = page.getByTestId("acquaintance-reveal-btn");
    const dontKnow = page.getByTestId("acquaintance-rating-dont-know");
    const done = page
      .getByTestId("acquaintance-completed")
      .or(page.getByTestId("lesson-complete-screen"));
    const sides: TrainingSide[] = [];

    for (
      let i = 0;
      i < 15 && !(await training.isVisible().catch(() => false));
      i++
    ) {
      await next.click({ timeout: 2_000 }).catch(() => undefined);
      await slide
        .waitFor({ state: "hidden", timeout: 700 })
        .then(() => true)
        .catch(() => false);
    }
    await expect(training, "тренировка после показа слова").toBeVisible({
      timeout: 15_000,
    });

    // The hand is random: walk the training cards until the long word is
    // dealt, measuring both the front and the revealed answer of each card.
    for (let card = 0; card < 12; card++) {
      if (await done.isVisible().catch(() => false)) break;
      const front = await measureTrainingSide(
        page,
        "acquaintance-training-front",
      );
      if (front) sides.push(front);
      if (await reveal.isVisible().catch(() => false)) {
        await reveal.click({ timeout: 3_000 }).catch(() => undefined);
      }
      const answer = await measureTrainingSide(
        page,
        "acquaintance-training-answer",
      );
      if (answer) sides.push(answer);
      if (sides.some((side) => side.word.includes("国際オリンピック委員会"))) {
        break;
      }
      if (await dontKnow.isVisible().catch(() => false)) {
        await dontKnow.click({ timeout: 3_000 }).catch(() => undefined);
      } else {
        await next.click({ timeout: 2_000 }).catch(() => undefined);
      }
    }

    console.log(`T1938 training sides ${JSON.stringify(sides)}`);
    await test.info().attach("training-kinsoku", {
      body: JSON.stringify(sides),
      contentType: "application/json",
    });
    await evidence(page, "training-kinsoku-390");
    const carrying = sides.filter((side) =>
      side.word.includes("国際オリンピック委員会"),
    );
    expect(
      carrying.length,
      `тренировка показывает длинное слово: ${JSON.stringify(sides)}`,
    ).toBeGreaterThan(0);
    expect(
      carrying.filter((side) => side.breaks.length > 0 || !side.ok),
      `перенос перед малой каной: ${JSON.stringify(carrying)}`,
    ).toEqual([]);
  },
);
