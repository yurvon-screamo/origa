import { expect, type Page } from "@playwright/test";

import { LessonPage } from "../../pages/lesson.page.ts";
import { descriptors } from "../inventory.generated.ts";
import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
  requiredPin,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { detectKind } from "./review-body.ts";
import { waitForAppReady } from "./simple-page.ts";

/**
 * The feedback channel of the lesson: the report button in the lesson
 * header, the opened modal and its filled state.
 *
 * The `due-corpus` preset opens the lesson straight into the review
 * body. The earlier `with-word` hand had to be walked to the reveal
 * before the modal would open; with a due queue the report entry is
 * reachable in the card phase the screen documents.
 *
 * The hand is pinned (ADR-096): the catalog `lessonSeed` fixes the
 * first card on every profile, so a forced recapture redraws the same
 * card instead of a fresh lottery draw. The walk never advances the
 * card — the frames all document the dealt first card and its report
 * modal.
 */

/**
 * Waits until webfonts are applied and the element's box stops moving.
 * A frame taken while a font swap or the entrance transition is still
 * settling rasterizes text at a fractional offset that varies per run
 * (uwuwu#2747: consecutive pinned captures differed by AA-level diffs
 * of dozens of pixels in the card glyphs and the modal text).
 */
async function waitSettled(page: Page, testId: string): Promise<void> {
  await page.evaluate(() => document.fonts.ready);
  let previous = "";
  for (let attempt = 0; attempt < 20; attempt += 1) {
    const box = await page.getByTestId(testId).first().boundingBox();
    const key =
      box === null
        ? "null"
        : `${box.x},${box.y},${box.width},${box.height}`;
    if (key === previous && key !== "null") return;
    previous = key;
    await page.waitForTimeout(150);
  }
}

const GOALS: ReadonlySet<string> = new Set([
  "lesson-header-report-disabled",
  "feedback-modal-subject",
  "feedback-modal-reasons",
  "feedback-modal-focus",
  "feedback-modal-filled",
]);

export const feedbackFormScenario: ShotScenario = {
  ...descriptors["feedback-form"],
  async run({ page }, sink) {
    const pin = requiredPin("feedback-form");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-header")
      .waitFor({ state: "visible", timeout: 60_000 });
    const lesson = new LessonPage(page);
    await lesson.expectLessonVisible();
    await waitForAppReady(page);

    // 1) Lesson header with the report button in the card phase.
    // The header mounts before the card: framing it on the
    // «Подготовка карточек для урока…» не задокументированный экран.
    await expect(lesson.lessonCard).toBeVisible({ timeout: 60_000 });
    await expect(lesson.lessonLoading).toBeHidden({ timeout: 60_000 });
    await page
      .getByTestId("lesson-report-btn")
      .waitFor({ state: "visible", timeout: 60_000 });

    // Name the dealt card before framing it: a hand that drifted from
    // the pin fails as a pin drift, not as a silently different frame.
    expectPinnedHand([await detectKind(page)], pin.expect);

    // Settle before framing: fonts applied and the card box stable
    // (see waitSettled).
    await waitSettled(page, "lesson-card-root");

    const captured = new Set<string>();
    const headerShot = await sink.shot("lesson-header-report-disabled", {
      marker: "lesson-report-btn",
    });
    if (headerShot.file !== "") captured.add("lesson-header-report-disabled");

    // 2) The modal opened from the lesson header.
    await page.getByTestId("lesson-report-btn").click();
    await expect(page.getByTestId("feedback-modal")).toBeVisible({
      timeout: 15_000,
    });
    // Same settle for the modal entrance (see waitSettled).
    await waitSettled(page, "feedback-modal");
    const subjectShot = await sink.shot("feedback-modal-subject", {
      marker: "feedback-modal",
    });
    if (subjectShot.file !== "") captured.add("feedback-modal-subject");

    // 3) Quick reasons picked (uwuwu#1800): multiselect, no required mark.
    await page.getByTestId("feedback-reason-typo").click();
    await page.getByTestId("feedback-reason-translation").click();
    const reasonsShot = await sink.shot("feedback-modal-reasons", {
      marker: "feedback-reasons",
    });
    if (reasonsShot.file !== "") captured.add("feedback-modal-reasons");

    // 4) Comment field focused: the placeholder hides so the caret never
    // overlaps the hint text (uwuwu#1800, US-2).
    await page.getByTestId("feedback-message-input").click();
    const focusShot = await sink.shot("feedback-modal-focus", {
      marker: "feedback-message-input",
    });
    if (focusShot.file !== "") captured.add("feedback-modal-focus");

    // 5) The same modal with a filled message.
    await page
      .getByTestId("feedback-message-input")
      .fill("Чтение не соответствует карточке");
    const filledShot = await sink.shot("feedback-modal-filled", {
      marker: "feedback-message-input",
    });
    if (filledShot.file !== "") captured.add("feedback-modal-filled");

    expectPinnedGoals(captured, GOALS, pin.expect.withinCards);
  },
};
