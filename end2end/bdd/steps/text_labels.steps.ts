import { expect } from "@playwright/test";

import { test, Then } from "../fixtures";
import {
  brokenKinsokuLines,
  measureWordLines,
} from "../../helpers/kinsoku_lines.ts";
import { captureEvidence } from "../../helpers/evidence.ts";
import { walkLessonGrammarTables } from "../../helpers/lesson_grammar_tables.ts";

interface ButtonLabel {
  id: string;
  text: string;
  clipped: boolean;
  overflow: string;
  glyphsOutsideButton: number;
  buttonOverflows: boolean;
}

/** Completion buttons: measure the real glyphs and the label's overflow. */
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
        overflow: getComputedStyle(text).overflow,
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
  await captureEvidence(
    page,
    `lesson-complete-labels-${page.viewportSize()?.width}`,
  );
  expect(missing, "обе кнопки завершения на экране").toEqual([]);
  expect(labels.length, "измерены обе подписи").toBe(2);
  // A Ghost button can be wider than its .btn-text span: scrollWidth alone
  // flags a correct 320px label. The defect is glyphs outside the button, an
  // overflowing button, or a hidden span that actually cut the text (C5).
  expect(
    labels.filter(
      (label) =>
        label.glyphsOutsideButton > 0 ||
        label.buttonOverflows ||
        (label.overflow === "hidden" && label.clipped),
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

Then(
  "таблица слайдов грамматики урока не выходит за карточку",
  async ({ page }) => {
    const { seen, found } = await walkLessonGrammarTables(page);
    await test.info().attach("lesson-grammar-tables", {
      body: JSON.stringify({ seen, found }),
      contentType: "application/json",
    });
    await captureEvidence(page, "lesson-grammar-tables-390");
    expect(seen, `слайд показа и детали: ${JSON.stringify(seen)}`).toEqual(
      expect.arrayContaining(["presentation", "details"]),
    );
    expect(found.length, "таблицы на обоих слайдах").toBeGreaterThan(0);
    expect(
      found.filter((table) => !table.hasScrollWrapper),
      "таблица обёрнута в контейнер прокрутки",
    ).toEqual([]);
    expect(
      found.filter(
        (table) => !["auto", "scroll"].includes(table.wrapperOverflowX ?? ""),
      ),
      "обёртка действительно прокручивается",
    ).toEqual([]);
    expect(
      found.filter(
        (table) =>
          table.wrapperWidth === null || table.tableWidth <= table.wrapperWidth,
      ),
      "фикстура: таблица шире обёртки — сменился корпус?",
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
    const remember = page.getByTestId("acquaintance-rating-remember");
    const done = page
      .getByTestId("acquaintance-completed")
      .or(page.getByTestId("lesson-complete-screen"));
    const width = page.viewportSize()?.width ?? 0;
    const captured = new Set<string>();

    for (
      let i = 0;
      i < 15 && !(await training.isVisible().catch(() => false));
      i++
    ) {
      await next.click({ timeout: 2_000 }).catch(() => undefined);
      await slide
        .waitFor({ state: "hidden", timeout: 700 })
        .catch(() => undefined);
    }
    await expect(training, "тренировка после показа слова").toBeVisible({
      timeout: 15_000,
    });

    // The coin decides which side carries the word; walk the whole training
    // with «Помню» and measure both sides of every card. The frame belongs
    // to the surface that actually carries the word, not to the final screen.
    const sides: TrainingSide[] = [];
    let cards = 0;
    let reachedEnd = false;
    for (let i = 0; i < 80; i++) {
      if (await done.isVisible().catch(() => false)) {
        reachedEnd = true;
        break;
      }
      if (!(await reveal.isVisible().catch(() => false))) {
        await reveal
          .waitFor({ state: "visible", timeout: 5_000 })
          .catch(() => undefined);
        if (await done.isVisible().catch(() => false)) {
          reachedEnd = true;
          break;
        }
      }
      cards++;
      for (const [id, kind] of [
        ["acquaintance-training-front", "front"],
        ["acquaintance-training-answer", "answer"],
      ] as const) {
        if (
          kind === "answer" &&
          (await reveal.isVisible().catch(() => false))
        ) {
          await reveal.click({ timeout: 3_000 }).catch(() => undefined);
        }
        const side = await measureTrainingSide(page, id);
        if (!side) continue;
        sides.push(side);
        if (
          side.word.includes("国際オリンピック委員会") &&
          !captured.has(kind)
        ) {
          const word = page
            .getByTestId(id)
            .locator("p.font-serif.text-5xl")
            .first();
          await expect(word, "слово видимо перед кадром").toBeVisible();
          await captureEvidence(page, `training-kinsoku-${kind}-${width}`);
          captured.add(kind);
        }
      }
      await remember
        .waitFor({ state: "visible", timeout: 5_000 })
        .catch(() => undefined);
      await remember.click({ timeout: 3_000 }).catch(() => undefined);
      await remember
        .waitFor({ state: "hidden", timeout: 5_000 })
        .catch(() => undefined);
    }

    await test.info().attach("training-kinsoku", {
      body: JSON.stringify({
        cards,
        reachedEnd,
        closed: page.isClosed(),
        sides,
      }),
      contentType: "application/json",
    });
    expect(
      reachedEnd,
      `тренировка не дошла до конца: cards=${cards}, сторон=${sides.length}, страница ${
        page.isClosed() ? "закрыта" : "жива"
      }`,
    ).toBe(true);
    expect(
      sides.filter((side) => side.id === "acquaintance-training-answer").length,
      "ответ тренировки измерен в этом прогоне",
    ).toBeGreaterThan(0);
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
