import type { Page } from "@playwright/test";

import { waitForVisible } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import { pinnedLessonRoute, requiredPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { ADVANCES } from "./review-body.ts";
import { isVisible } from "./review-body-detection.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";

/** Both sides of the card are goals: a miss is a drift, not a shorter walk. */
const GOALS: ReadonlySet<string> = new Set([
  "audio-recall-question",
  "audio-recall-answer",
]);

/** ADR-029/031: the action row is the card's bottom sibling, not its
 * vertically centered content. Relations only, no proportional numbers. */
async function expectActionRowBelowCard(page: Page): Promise<void> {
  const card = await page.getByTestId("audio-recall-card-root").boundingBox();
  const button = await page.getByTestId("audio-recall-know-btn").boundingBox();
  const content = await page.getByTestId("lesson-content").boundingBox();
  if (!card || !button || !content) {
    throw new Error("audio-recall layout probe: a bounding box is missing");
  }
  if (button.y < card.y + card.height - 1) {
    throw new Error("the self-assessment row must start below the card");
  }
  if (button.y + button.height > content.y + content.height + 1) {
    throw new Error("the self-assessment row must stay inside lesson-content");
  }
}

/** An audio-recall card: question and answered side, on the pinned hand. */
export const lessonAudioRecallScenario: ShotScenario = {
  ...descriptors["lesson-audio-recall"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-audio-recall");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await walkPinnedHand(page, "lesson-audio-recall", pin, {
      goals: GOALS,
      advances: ADVANCES,
      visit: async (current) => {
        if (
          !(await isVisible(
            current.getByTestId("audio-recall-card-root"),
            2_000,
          ))
        ) {
          return [];
        }
        // The question side is framed when its reveal control is there —
        // wait for that marker instead of guessing a settle duration.
        await waitForVisible(current.getByTestId("audio-recall-reveal-btn"), {
          label: "audio-recall question reveal",
          timeoutMs: 10_000,
        });
        const captured: string[] = [];
        // The question side carries the row source marker, not the page
        // shell: a settled root proves the framed screen.
        const question = await sink.shot("audio-recall-question", {
          marker: "audio-recall-card-root",
        });
        if (question.file !== "") captured.push("audio-recall-question");
        await current
          .getByTestId("audio-recall-reveal-btn")
          .click({ timeout: 4_000 })
          .catch(() => undefined);
        if (
          !(await isVisible(
            current.getByTestId("audio-recall-know-btn"),
            10_000,
          ))
        ) {
          throw new Error("audio-recall answer side never appeared");
        }
        await expectActionRowBelowCard(current);
        const answer = await sink.shot("audio-recall-answer", {
          marker: "audio-recall-know-btn",
        });
        if (answer.file !== "") captured.push("audio-recall-answer");
        return captured;
      },
    });
  },
};
