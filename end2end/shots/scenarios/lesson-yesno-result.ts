import { expect, type Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import { pinnedLessonRoute, requiredPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotSink } from "../types.ts";
import { ADVANCES, isVisible } from "./review-body.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";

/**
 * Every frame of the scenario is a goal: a hand that never deals the
 * single-select quiz fails as a drift instead of passing without the frame.
 */
export const GOALS: ReadonlySet<string> = new Set([
  "yesno",
  "yesno-expanded",
  "quiz",
  "quiz-expanded",
]);

/**
 * uwuwu#937: the НЕТ/ДА row must clear the card by the same 16px as «Не знаю»
 * in the SHIPPED bundle. The wasm pin injects input.css directly; this one
 * catches a broken tailwind build/content glob.
 */
async function expectYesnoActionGap(page: Page): Promise<void> {
  const actionGap = await page.evaluate(() => {
    const noRow =
      document.querySelector('[data-testid="yesno-no-btn"]')?.parentElement ??
      null;
    const dontKnow = document.querySelector(
      '[data-testid="yesno-dont-know-btn"]',
    );
    const card = document.querySelector('[data-testid="lesson-card-root"]');
    const marginTop = (el: Element | null) =>
      el ? getComputedStyle(el).marginTop : null;
    const rowTop = noRow?.getBoundingClientRect().top ?? NaN;
    const cardBottom = card?.getBoundingClientRect().bottom ?? NaN;
    return {
      noRow: marginTop(noRow),
      dontKnow: marginTop(dontKnow),
      gap: rowTop - cardBottom,
    };
  });
  expect(actionGap.noRow, "ряд НЕТ/ДА: margin-top").toBe("16px");
  expect(actionGap.dontKnow, "кнопка «Не знаю»: margin-top").toBe(
    actionGap.noRow,
  );
  // Контракт — mt-4 (16 px), как у кнопки «Не знаю». Допуск ±0,5 px
  // покрывает субпиксельное округление границ, но не 12 или 20 px.
  expect(
    actionGap.gap,
    "зазор между рамкой карточки и рядом НЕТ/ДА: 16 px ±0,5",
  ).toBeCloseTo(16, 0);
}

/**
 * Frames the two result surfaces of the pinned hand: the yes/no result
 * without the pick echo (the verdict alone; a miss shows the answer), and
 * the single-select quiz result — the «тест-режим» surface. Both open the
 * full kanji card, whose details toggle unfolds radicals/writing/examples.
 *
 * The visit never advances the card: the walk owns the reveal/advance split,
 * so a multi quiz, a normal card or a writing card costs one step and no
 * goal. The multi quiz is left to the walk (the submit button is its
 * discriminator — quiz options exist on both variants): the walk submits it
 * and passes the result screen as a kindless step, and the goal it owes
 * (`quiz`) stays open — a hand that deals the multi quiz first is a
 * rejected candidate of the pin, not a shorter walk.
 */
export async function visitCard(
  page: Page,
  sink: ShotSink,
  done: ReadonlySet<string>,
): Promise<readonly string[]> {
  const captured: string[] = [];

  const yesno = page.getByTestId("yesno-no-btn");
  if (!done.has("yesno") && (await isVisible(yesno, 1_500))) {
    await expectYesnoActionGap(page);
    await yesno.click({ timeout: 4_000 }).catch(() => undefined);
    await page.waitForTimeout(600);
    const result = await sink.shot("yesno-result", {
      marker: "yesno-full-card-expand",
    });
    if (result.file !== "") captured.push("yesno");
    // The toggle of a kanji card renders unconditionally
    // (`kanji_card_details.rs:72`): the expanded frame is not optional, and
    // a frame whose marker does not settle leaves the goal open — the walk
    // ends as a drift instead of skipping the screen.
    await page
      .getByTestId("kanji-details-toggle")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(700);
    const expanded = await sink.shot("yesno-result-expanded", {
      marker: "kanji-details-toggle",
    });
    if (expanded.file !== "") captured.push("yesno-expanded");
    return captured;
  }

  const submit = page.getByTestId("quiz-submit-btn");
  if (await isVisible(submit, 1_000)) return captured;

  const option = page.getByTestId("quiz-option-0");
  if (!done.has("quiz") && (await isVisible(option, 1_500))) {
    await option.click({ timeout: 4_000 }).catch(() => undefined);
    await page.waitForTimeout(600);
    const result = await sink.shot("quiz-result", {
      marker: "quiz-feedback-strip",
    });
    if (result.file !== "") captured.push("quiz");
    await page
      .getByTestId("kanji-details-toggle")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(700);
    const expanded = await sink.shot("quiz-result-expanded", {
      marker: "kanji-details-toggle",
    });
    if (expanded.file !== "") captured.push("quiz-expanded");
  }
  return captured;
}

/**
 * The yes/no reading-quiz result (task 20261110100449): the ledger must
 * NOT echo the learner's Да/Нет pick (a pass shows the verdict alone, a
 * miss shows only the correct answer) and must offer the full kanji
 * card — readings + meaning visible, the details expand for
 * radicals/writing/examples (QuizFullCardExpand).
 *
 * The `due-corpus` preset makes the kanji cards due (everything else is
 * pushed out), so the lesson body is kanji only, and the review view of a
 * kanji is a random mix (reading quiz / meaning quiz / single quiz / yesno /
 * writing). The seed is picked so that the hand deals yesno and the
 * single-select quiz before the writing card: the frames are ordered, not
 * fished out of rerolls.
 */
export const lessonYesnoResultScenario: ShotScenario = {
  ...descriptors["lesson-yesno-result"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-yesno-result");
    const done = new Set<string>();
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await walkPinnedHand(page, pin, {
      goals: GOALS,
      advances: ADVANCES,
      visit: async (current) => {
        const captured = await visitCard(current, sink, done);
        for (const goal of captured) done.add(goal);
        return captured;
      },
    });
  },
};
