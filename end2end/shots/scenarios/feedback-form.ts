import { expect } from "@playwright/test";

import { LessonPage } from "../../pages/lesson.page.ts";
import { descriptors } from "../inventory.generated.ts";
import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
  requiredExpect,
  requiredPin,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { detectKind } from "./review-body-detection.ts";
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
    const order = requiredExpect(pin, "feedback-form");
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

    // Name the dealt card kind before framing it: a hand whose first
    // card is not the pinned kind fails as a pin drift. The kind check
    // alone cannot tell two same-kind cards apart — the card identity
    // is asserted on the modal subject plate below.
    expectPinnedHand([await detectKind(page)], order, "feedback-form");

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
    // The modal subject plate names the dealt card itself (seed 8
    // deals the kanji 題 on card 1 — the inventory pin note): a
    // same-kind hand swap fails here instead of silently reframing
    // the modal frames.
    await expect(page.getByTestId("feedback-subject")).toContainText("題");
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

    expectPinnedGoals(captured, GOALS, order.withinCards);
  },
};
