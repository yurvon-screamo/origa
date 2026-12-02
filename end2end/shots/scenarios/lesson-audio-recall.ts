import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { isVisible } from "./review-body.ts";
import { walkLessonCards } from "./lesson-view-walk.ts";

const CARD_BUDGET = 30;
const CONTROL_TIMEOUT = 4_000;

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
        await walkPage.waitForTimeout(700);
        // The question side carries the row source marker, not the
        // page shell: a settled root proves the framed screen.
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
