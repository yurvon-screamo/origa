import { expect } from "@playwright/test";

import { LessonPage } from "../../pages/lesson.page.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAppReady } from "./simple-page.ts";

/**
 * The feedback channel of the lesson: the report button in the lesson
 * header, the opened modal and its filled state.
 *
 * The `due-corpus` preset opens the lesson straight into the review
 * body. The earlier `with-word` hand had to be walked to the reveal
 * before the modal would open; with a due queue the report entry is
 * reachable in the card phase the screen documents.
 */
export const feedbackFormScenario: ShotScenario = {
  ...descriptors["feedback-form"],
  async run({ page }, sink) {
    await page.goto("/lesson");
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
    await sink.shot("lesson-header-report-disabled", {
      marker: "lesson-report-btn",
    });

    // 2) The modal opened from the lesson header.
    await page.getByTestId("lesson-report-btn").click();
    await expect(page.getByTestId("feedback-modal")).toBeVisible({
      timeout: 15_000,
    });
    await sink.shot("feedback-modal-subject", { marker: "feedback-modal" });

    // 3) Quick reasons picked (uwuwu#1800): multiselect, no required mark.
    await page.getByTestId("feedback-reason-typo").click();
    await page.getByTestId("feedback-reason-translation").click();
    await sink.shot("feedback-modal-reasons", { marker: "feedback-reasons" });

    // 4) Comment field focused: the placeholder hides so the caret never
    // overlaps the hint text (uwuwu#1800, US-2).
    await page.getByTestId("feedback-message-input").click();
    await sink.shot("feedback-modal-focus", {
      marker: "feedback-message-input",
    });

    // 5) The same modal with a filled message.
    await page
      .getByTestId("feedback-message-input")
      .fill("Чтение не соответствует карточке");
    await sink.shot("feedback-modal-filled", {
      marker: "feedback-message-input",
    });
  },
};
