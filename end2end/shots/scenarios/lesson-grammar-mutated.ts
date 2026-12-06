import { expect } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The GrammarMutated review view: a known verb drawn with a mutation of
 * a known grammar rule.
 *
 * Like Reversed, the view has no own test id — the walk calls it
 * `normal`. The proof is the pinned hand plus two frames: the front
 * shows the inflected form, the answer shows the rule description and
 * its disclosure toggle (the toggle is the visible discriminator; the
 * seeded vocabulary card has no other disclosure). The `due-card-forms`
 * preset seeds the verb and the ～ます rule; re-pin by the procedure in
 * `end2end/AGENTS.md` using that disclosure as the criterion.
 */
// Probe 2026-12-06 on this preset: seed 1 deals the inflected prompt
// «読みます» and the rule disclosure on the answer side.
const SEED = 1;

const CJK = /[\u3040-\u30ff\u3400-\u9fff]/;

export const lessonGrammarMutatedScenario: ShotScenario = {
  ...descriptors["lesson-grammar-mutated"],
  async run({ page }, sink) {
    await page.goto(`/lesson?seed=${SEED}`);
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await page
      .getByTestId("lesson-show-answer-btn")
      .waitFor({ state: "visible", timeout: 60_000 });

    const front = await page
      .locator('[data-testid="lesson-card-root"]')
      .innerText();
    expect(front, "the mutated prompt is an inflected Japanese form").toMatch(
      CJK,
    );
    await page.waitForTimeout(700);
    await sink.shot("grammar-mutated-front", {
      marker: "lesson-show-answer-btn",
    });

    await page.getByTestId("lesson-show-answer-btn").click({ timeout: 10_000 });
    await page
      .getByTestId("lesson-rating-btn-again")
      .waitFor({ state: "visible", timeout: 20_000 });
    // The rule details disclosure exists only for cards carrying a
    // grammar_info — a plain vocabulary answer has none.
    await expect(
      page.getByRole("button", { name: /Подробнее|Свернуть/ }).first(),
    ).toBeVisible({ timeout: 10_000 });
    await page.waitForTimeout(700);
    await sink.shot("grammar-mutated-answer", {
      marker: "lesson-rating-btn-again",
    });
  },
};
