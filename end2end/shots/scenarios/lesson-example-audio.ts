import type { Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { pinnedLessonRoute, requiredPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { ADVANCES } from "./review-body.ts";
import { isVisible } from "./review-body-detection.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";

/** The audio-driven question side is the scenario's only goal. */
const GOALS: ReadonlySet<string> = new Set(["example-audio-question"]);

/**
 * The first example card of a cold hand may still be loading its sentence
 * chunk; the audio button mounts once the sentence resolves.
 */
const AUDIO_WAIT_MS = 45_000;

/**
 * Whether the question side reads as text.
 *
 * The text mode renders the sentence through `ExampleRubyText` — a
 * `span.furigana-text` wrapper that always renders, empty text included
 * (`example_ruby_text.rs`); the audio mode hides the sentence behind the
 * sound and shows only the listen copy (`example_recall_card.rs`). The copy
 * itself is no proof: a product copy change would read as a drift.
 */
export async function questionReadsAsText(page: Page): Promise<boolean> {
  return await page
    .getByTestId("lesson-example-ja")
    .locator("span.furigana-text")
    .first()
    .isVisible()
    .catch(() => false);
}

/**
 * The example card in audio mode: the sentence hides behind the speaker.
 *
 * The `due-examples` preset makes exactly three example cards due, so the
 * pinned hand is example-only. The seed orders the audio mode onto a card
 * that is not the first one: on a cold session the first example card can
 * come up unavailable (the sentence chunk race, #2104), and a target on it
 * would never settle. An unavailable card is passed as a nameless step — it
 * is not a drift on its own; the run is red only when the goal is not
 * captured at all.
 */
export const lessonExampleAudioScenario: ShotScenario = {
  ...descriptors["lesson-example-audio"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-example-audio");
    const done = new Set<string>();
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await walkPinnedHand(page, "lesson-example-audio", pin, {
      goals: GOALS,
      advances: ADVANCES,
      visit: async (current) => {
        if (done.has("example-audio-question")) return [];
        if (
          !(await isVisible(
            current.getByTestId("lesson-example-recall-card"),
            1_500,
          ))
        ) {
          return [];
        }
        // An unavailable card mounts its notice with the card itself
        // (`example_recall_card.rs`, the `load_failed` branch), and the
        // card above is already waited for: the state is read as it is
        // instead of paying a miss timeout on every example card.
        const unavailable = await current
          .getByTestId("lesson-example-unavailable")
          .isVisible()
          .catch(() => false);
        if (unavailable) return [];
        // #2253: the audio-mode marker is the central `play` button
        // inside the card; the header button (`lesson-example-audio`)
        // shows only on the answer side and would be a wrong wait here.
        if (!(await isVisible(current.getByTestId("play"), AUDIO_WAIT_MS))) {
          return [];
        }
        if (await questionReadsAsText(current)) return [];
        await current.waitForTimeout(700);
        const frame = await sink.shot("example-audio-question", {
          marker: "play",
        });
        if (frame.file === "") return [];
        done.add("example-audio-question");
        return ["example-audio-question"];
      },
    });
  },
};
