import { expect, type Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { pinnedLessonRoute, requiredPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotSink } from "../types.ts";
import { ADVANCES } from "./review-body.ts";
import { isVisible } from "./review-body-detection.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";

/**
 * Every frame of the scenario is a goal: a hand that never deals the
 * single-select quiz fails as a drift instead of passing without the frame.
 */
export const GOALS: ReadonlySet<string> = new Set(["quiz", "quiz-expanded"]);

/**
 * uwuwu#2251 geometry of the «Радикалы» block on mobile: the header
 * bbox must not exceed 0.25 of the card width, and the radical glyph
 * top must align with the first text line box top within one line
 * height. Desktop keeps the row layout, so the check is gated to
 * narrow viewports.
 */
async function expectRadicalsGeometry(page: Page): Promise<void> {
  const viewport = page.viewportSize?.() ?? null;
  if (!viewport || viewport.width >= 640) return;
  const metrics = await page.evaluate(() => {
    const card = document.querySelector('[data-testid="lesson-card-root"]');
    const labels = Array.from(
      document.querySelectorAll(".lesson-detail-label"),
    );
    const label = labels.find((el) =>
      (el.textContent ?? "").includes("Радикалы"),
    );
    if (!card || !label) return null;
    const row = label.parentElement;
    const chip = row
      ? Array.from(row.querySelectorAll("div")).find((el) =>
          el.className.includes("px-2"),
        )
      : undefined;
    if (!chip) return null;
    const glyph = chip.querySelector("p");
    const textRoot = chip.querySelector("div div") ?? chip;
    let lineTop = Number.NaN;
    let lineHeight = Number.NaN;
    const walker = document.createTreeWalker(textRoot, NodeFilter.SHOW_TEXT);
    let node = walker.nextNode();
    while (node) {
      if ((node.textContent ?? "").trim() !== "") {
        const range = document.createRange();
        range.selectNodeContents(node);
        const rect = range.getClientRects()[0];
        if (rect) {
          lineTop = rect.top;
          lineHeight = rect.height;
        }
        break;
      }
      node = walker.nextNode();
    }
    return {
      labelWidth: label.getBoundingClientRect().width,
      cardWidth: card.getBoundingClientRect().width,
      glyphTop: glyph?.getBoundingClientRect().top ?? Number.NaN,
      lineTop,
      lineHeight,
    };
  });
  // No metrics (unit-test fakes evaluate to nothing): the geometry
  // contract is proven by the live capture run, not by fakes.
  if (!metrics) return;
  expect(
    metrics.labelWidth,
    "the «Радикалы» header fits a quarter of the card width",
  ).toBeLessThanOrEqual(0.25 * metrics.cardWidth);
  expect(
    Math.abs(metrics.glyphTop - metrics.lineTop),
    "the radical glyph aligns with the first description line",
  ).toBeLessThanOrEqual(metrics.lineHeight);
}

/**
 * Frames the single-select quiz result of the pinned hand — the
 * «тест-режим» surface — and the full kanji card it expands into
 * (radicals/writing/examples behind the details toggle).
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

  const submit = page.getByTestId("quiz-submit-btn");
  if (await isVisible(submit, 1_000)) return captured;

  const option = page.getByTestId("quiz-option-0");
  if (!done.has("quiz") && (await isVisible(option, 1_500))) {
    await option.click({ timeout: 4_000 }).catch(() => undefined);
    await page.waitForTimeout(600);
    const result = await sink.shot("quiz-result", {
      marker: "quiz-result-body",
    });
    if (result.file !== "") captured.push("quiz");
    await page
      .getByTestId("kanji-details-toggle")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(700);
    await expectRadicalsGeometry(page);
    const expanded = await sink.shot("quiz-result-expanded", {
      marker: "kanji-details-toggle",
    });
    if (expanded.file !== "") captured.push("quiz-expanded");
  }
  return captured;
}

/**
 * The kanji quiz result and the expanded kanji card (task
 * 20261110100449): the ledger shows the verdict and must offer the
 * full kanji card — readings + meaning visible, the details expand
 * for radicals/writing/examples (QuizFullCardExpand).
 *
 * The `due-corpus` preset makes the kanji cards due (everything else is
 * pushed out), so the lesson body is kanji only. Kanji yes/no was
 * removed from the product (uwuwu#3447 slice 1, 6896e7c89: "Yes/no
 * stays for vocabulary") — the former yesno goals of this scenario
 * could not be re-pinned by any seed (40 candidates, uwuwu#3493), so
 * the scenario now proves the quiz result; the vocabulary yes/no
 * surface is framed by lesson-review-body. The seed puts the
 * single-select quiz ahead of the writing card: frames are ordered,
 * not fished out of rerolls.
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
    await walkPinnedHand(page, "lesson-yesno-result", pin, {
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
