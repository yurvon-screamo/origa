import { expect } from "@playwright/test";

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
    // its container appearing proves only that the chunk arrived.
    const container = page.getByTestId("word-detail-examples");
    await waitForVisible(container, {
      label: "word detail examples chunk",
      timeoutMs: 30_000,
    });
    // The cards mount before the dictionary warms up: every Japanese
    // sentence shows the "Загрузка словарей…" spinner until the token
    // translator is ready — so a frame taken on the merely visible
    // container proves a placeholder, not the screen (origa#2727).
    // The spinner gate covers the whole container, not just the first
    // card: the full-page frame shows them all. Its budget sits above
    // the product dictionary budget (30 s), so a warm-up expiring into
    // the plain fallback fails deterministically on the token gate
    // below instead of racing the spinner count.
    await expect(container.getByTestId("translator-dict-loading")).toHaveCount(
      0,
      { timeout: 45_000 },
    );
    // Absence of the spinner alone is not the proof: on a failed or
    // expired warm-up the product falls back to plain text without
    // furigana, and the spinner is gone either way. Tokens exist only
    // in the ready branch, so insist on them in the first sentence.
    // A raw CSS selector is sanctioned here: the tokens carry no
    // data-testid.
    const firstSentence = container
      .getByTestId("word-detail-example-sentence")
      .first();
    await expect(
      firstSentence.locator(".token-word, .token-plain").first(),
    ).toBeVisible({ timeout: 30_000 });
    await waitForFontsReady(page);
    await sink.shot("detail-full", {
      fullPage: true,
      marker: "word-detail-word",
    });
    await sink.shot("detail-viewport", { marker: "word-detail-word" });
  },
};
