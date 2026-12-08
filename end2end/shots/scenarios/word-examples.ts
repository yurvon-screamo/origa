import { waitForFontsReady, waitForVisible } from "../../helpers/wait.ts";
import { gotoWordsRoute } from "../words-route.ts";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The word detail page of a translated word.
 *
 * The page shows the dictionary entry with its examples — the screen the
 * example-sentence feature (issue #528) landed on.
 */
export const wordExamplesScenario: ShotScenario = {
  ...descriptors["word-examples"],
  async run({ page }, sink) {
    await gotoWordsRoute(
      page,
      `/words/${encodeURIComponent(process.env.SHOT_WORD ?? "あさ")}`,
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
