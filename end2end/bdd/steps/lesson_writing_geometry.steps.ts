import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { getAppBaseUrl } from "../../config";
import { dueCorpus } from "../../shots/presets/due-corpus.ts";
import { pinnedLessonRoute, requiredPin } from "../../shots/pin.ts";
import { waitPracticeSettled } from "../../helpers/practice_settle";

/**
 * uwuwu#2253: the large writing-canvas geometry pin (task slice 2
 * acceptance triple) as a BDD-gated scenario — the shots capture is
 * not run in CI, so the geometry carrier lives here. Extracted from
 * lesson.steps.ts to keep that file under the qlty complexity
 * threshold (test-review Low).
 */

Given("у пользователя готова рука кандзи с письмом", async ({ page }) => {
  // The due-corpus preset of the shots scenario lesson-reading-quiz:
  // a full imported corpus whose due queue is kanji cards only, so the
  // pinned hand (seed 5) deals the writing card deterministically.
  // Applied here — before any onboarding skip — because the preset
  // itself drives the onboarding import on a fresh profile.
  await dueCorpus({ page, baseURL: getAppBaseUrl() });
});

When(
  "пользователь открывает закреплённую руку письма на desktop 1280x800",
  async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(pinnedLessonRoute(requiredPin("lesson-reading-quiz")));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    // Walk the pinned hand like the shots scenario does: answer each
    // card with its own controls until the writing card appears. The
    // walk is bounded — a hand that never deals the writing card is a
    // drift (re-pin the shots scenario), not a retry.
    const writingCanvas = page.getByTestId("writing-practice-canvas");
    let found = false;
    // Bound 60, not the pin's 12: a wrong quiz answer re-queues its
    // card (Again semantics), so the writing card's position in the
    // walk depends on which answers landed wrong — the hand itself
    // is 27 cards. 60 covers a full hand plus re-queues; a card the
    // walk truly cannot advance still fails the bound as a drift.
    for (let card = 1; card <= 60; card += 1) {
      if (await writingCanvas.isVisible().catch(() => false)) {
        found = true;
        break;
      }
      if (
        await page
          .getByTestId("lesson-complete-screen")
          .isVisible()
          .catch(() => false)
      ) {
        break;
      }
      await advanceLessonCard(page);
    }
    expect(
      found,
      "the pinned hand must deal the writing card within 60 walked cards",
    ).toBe(true);
  },
);

/** Advances one lesson card past its question side (shots walk mirror). */
async function advanceLessonCard(page: Page): Promise<void> {
  // Bounded waits, not instant isVisible probes: a card still
  // settling (answer side animating in, art resolving) must not be
  // read as "control absent" and skipped into a stuck loop.
  const visible = async (testId: string): Promise<boolean> =>
    page
      .getByTestId(testId)
      .waitFor({ state: "visible", timeout: 2_000 })
      .then(() => true)
      .catch(() => false);
  const click = async (testId: string): Promise<void> => {
    await page
      .getByTestId(testId)
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(500);
  };
  // Quiz cards: the submit button appears only after a selection (and
  // a bare submit would not advance anyway) — pick the first option,
  // submit when offered, then take the feedback's next button.
  const optionCount = await page
    .locator('[data-testid^="quiz-option-"]')
    .count()
    .catch(() => 0);
  if (optionCount > 0) {
    await click("quiz-option-0");
    if (await visible("quiz-submit-btn")) await click("quiz-submit-btn");
    await click("lesson-card-next-btn");
    return;
  }
  // A card whose reveal already landed (a previous advance click
  // revealed it but its rating click missed) shows the rating buttons
  // directly — rate it instead of looking for a reveal that is gone.
  if (await visible("lesson-rating-btn-good")) {
    await click("lesson-rating-btn-good");
    return;
  }
  const pairs: ReadonlyArray<readonly [string, string]> = [
    ["yesno-no-btn", "lesson-card-next-btn"],
    ["audio-recall-reveal-btn", "audio-recall-know-btn"],
    ["lesson-show-answer-btn", "lesson-rating-btn-again"],
    ["lesson-card-next-btn", "lesson-card-next-btn"],
  ];
  for (const [revealId, advanceId] of pairs) {
    if (await visible(revealId)) {
      await click(revealId);
      if (advanceId !== revealId) await click(advanceId);
      return;
    }
  }
  await page.waitForTimeout(700);
}

Then(
  "холст письма в уроке занимает основную часть карточки",
  async ({ page }) => {
    const viewport = page.viewportSize();
    expect(viewport, "the scenario viewport must be set").not.toBeNull();
    expect(
      `${viewport!.width}x${viewport!.height}`,
      "the acceptance triple is calibrated for 1280x800 (54svh ceiling)",
    ).toBe("1280x800");
    // Terminal settle, then a loud fail on the error branch: the
    // pinned hand's writing kanji art (食) is listed in
    // end2end/cdn-manifest.txt, so the error branch here means the
    // CI corpus mirror lost the art — a broken fixture contour, not
    // a layout to measure (the error block is taller and would also
    // skew the shares). uwuwu#2253.
    const settled = await waitPracticeSettled(
      page,
      "writing-practice-progress",
      "writing-practice-canvas",
    );
    expect(
      settled,
      "kanji art unavailable in the e2e corpus mirror is a broken fixture contour: " +
        "the pinned writing kanji's SVG must be listed in end2end/cdn-manifest.txt " +
        "(kanji_animations/食.svg) so the CI mirror serves it; measuring the " +
        "error branch instead would skew the geometry shares",
    ).toBe("ready");
    // uwuwu#2553: no hint button in the settled lesson writing card.
    await expect(
      page.locator('[data-testid="writing-practice-hint-btn"]'),
    ).toHaveCount(0);
    const probe = await page.evaluate(() => {
      const canvas = document.querySelector(
        '[data-testid="writing-practice-canvas"]',
      );
      const card = document.querySelector('[data-testid="lesson-card-root"]');
      if (!canvas || !card) return null;
      const c = canvas.getBoundingClientRect();
      const r = card.getBoundingClientRect();
      const pad = getComputedStyle(card);
      return {
        width: c.width,
        height: c.height,
        innerWidth:
          r.width -
          Number.parseFloat(pad.paddingLeft) -
          Number.parseFloat(pad.paddingRight),
        innerHeight:
          r.height -
          Number.parseFloat(pad.paddingTop) -
          Number.parseFloat(pad.paddingBottom),
      };
    });
    expect(
      probe,
      "writing-practice-canvas and lesson-card-root must be rendered",
    ).not.toBeNull();
    const m = probe!;
    const context = `canvas ${m.width.toFixed(1)}x${m.height.toFixed(1)}px in ${m.innerWidth.toFixed(0)}x${m.innerHeight.toFixed(0)} inner card at 1280x800`;
    // Width and height separately: the squashed-canvas regression
    // (explicit height overriding aspect-ratio) keeps the width and
    // collapses the height — deriving shares from width alone would
    // pass it green. uwuwu#2253.
    expect(
      Math.abs(m.width - m.height),
      `canvas must stay square (${context})`,
    ).toBeLessThanOrEqual(2);
    expect(
      Math.min(m.width, m.height),
      `canvas side must be at least 430px (${context})`,
    ).toBeGreaterThanOrEqual(430);
    expect(
      m.height / m.innerHeight,
      `height share of the inner card must be at least 60% (${context})`,
    ).toBeGreaterThanOrEqual(0.6);
    expect(
      (m.width * m.height) / (m.innerWidth * m.innerHeight),
      `area share of the inner card must be at least 25% (${context})`,
    ).toBeGreaterThanOrEqual(0.25);
  },
);
