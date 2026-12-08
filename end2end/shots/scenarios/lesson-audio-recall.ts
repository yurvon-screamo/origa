import type { Page } from "@playwright/test";

import { waitForVisible } from "../../helpers/wait.ts";
import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { isVisible } from "./review-body.ts";
import { walkLessonCards } from "./lesson-view-walk.ts";

const CARD_BUDGET = 30;
const CONTROL_TIMEOUT = 4_000;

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

/** An audio-recall card: question and answered side. */
export const lessonAudioRecallScenario: ShotScenario = {
  ...descriptors["lesson-audio-recall"],
  async run({ page }, sink) {
    await page.goto("/lesson");
    const found = await walkLessonCards(
      page,
      async (walkPage) => {
        if (
          !(await isVisible(
            walkPage.getByTestId("audio-recall-card-root"),
            2_000,
          ))
        ) {
          return false;
        }
        // The question side is framed when its reveal control is there —
        // wait for that marker instead of guessing a settle duration.
        await waitForVisible(walkPage.getByTestId("audio-recall-reveal-btn"), {
          label: "audio-recall question reveal",
          timeoutMs: 10_000,
        });
        await sink.shot("audio-recall-question", {
          marker: "audio-recall-card-root",
        });
        await walkPage.getByTestId("audio-recall-reveal-btn").click();
        if (
          !(await isVisible(
            walkPage.getByTestId("audio-recall-know-btn"),
            10_000,
          ))
        ) {
          throw new Error("audio-recall answer side never appeared");
        }
        await expectActionRowBelowCard(walkPage);
        await sink.shot("audio-recall-answer", {
          marker: "audio-recall-know-btn",
        });
        return true;
      },
      CARD_BUDGET,
      CONTROL_TIMEOUT,
    );
    if (!found) {
      throw new Error("no audio-recall view in the bounded card walk");
    }
  },
};
