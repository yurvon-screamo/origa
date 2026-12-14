import { waitForFontsReady, waitForVisible } from "../../helpers/wait.ts";
import { gotoWordsRoute } from "../words-route.ts";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The word detail page of a translated word.
 *
 * The page shows the dictionary entry with its examples — the screen the
 * example-sentence feature (issue #528) landed on. The default word is
 * the uwuwu#920 screenshot word with eight RU translations, so the
 * committed frames prove the comma-joined flow on the detail page (a
 * one-translation default proved nothing); SHOT_WORD still overrides.
 */
export const wordExamplesScenario: ShotScenario = {
  ...descriptors["word-examples"],
  async run({ page }, sink) {
    await gotoWordsRoute(
      page,
      `/words/${encodeURIComponent(process.env.SHOT_WORD ?? "地")}`,
      "word-detail-word",
    );
    // The section renders nothing while the examples chunk is in flight;
    // its container appearing is the proof the chunk arrived.
    await waitForVisible(page.getByTestId("word-detail-examples"), {
      label: "word detail examples chunk",
      timeoutMs: 30_000,
    });
    await waitForFontsReady(page);
    await sink.shot("detail-full", {
      fullPage: true,
      marker: "word-detail-word",
    });
    await sink.shot("detail-viewport", { marker: "word-detail-word" });
  },
};
