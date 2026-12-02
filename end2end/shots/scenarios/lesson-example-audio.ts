import type { Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotSink } from "../types.ts";
import { clickFirstVisible, isVisible } from "./review-body.ts";

const CARD_BUDGET = 4;
const RELOAD_BUDGET = 2;
const AUDIO_WAIT_MS = 45_000;
// The audio-driven question side shows this locale-pinned copy instead
// of the sentence (`example_listen` in locales/ru.json). The speaker
// button alone is not enough: text-mode cards render it too. This is a
// temporary discriminator until the audio mode gets its own test id.
const LISTEN_HINT = "Прослушайте предложение";

const NEXT_CONTROLS = ["lesson-example-next", "lesson-example-understood"];

/** Walks example cards until the audio-driven question side is shown. */
async function findAudioMode(page: Page, sink: ShotSink): Promise<boolean> {
  for (let card = 0; card < CARD_BUDGET; card++) {
    if (
      await isVisible(page.getByTestId("lesson-example-unavailable"), 2_000)
    ) {
      if ((await clickFirstVisible(page, NEXT_CONTROLS, 2_000)) === null) {
        return false;
      }
      continue;
    }
    if (
      !(await isVisible(
        page.getByTestId("lesson-example-audio"),
        AUDIO_WAIT_MS,
      ))
    ) {
      return false;
    }
    const question = await page.getByTestId("lesson-example-ja").innerText();
    if (question.includes(LISTEN_HINT)) {
      await page.waitForTimeout(700);
      await sink.shot("example-audio-question", {
        marker: "lesson-example-audio",
      });
      return true;
    }
    if ((await clickFirstVisible(page, NEXT_CONTROLS, 2_000)) === null) {
      return false;
    }
  }
  return false;
}

/** The example card in audio mode: the sentence hides behind the speaker. */
export const lessonExampleAudioScenario: ShotScenario = {
  ...descriptors["lesson-example-audio"],
  async run({ page }, sink) {
    for (let attempt = 0; attempt < RELOAD_BUDGET; attempt++) {
      await page.goto("/lesson");
      await page
        .getByTestId("lesson-page")
        .waitFor({ state: "visible", timeout: 90_000 });
      if (await findAudioMode(page, sink)) return;
      await page.reload({ waitUntil: "domcontentloaded" });
    }
    throw new Error("no example audio-mode card in the bounded walk");
  },
};
