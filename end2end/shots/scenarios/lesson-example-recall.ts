import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import {
  expectPinnedHand,
  pinnedLessonRoute,
  requiredPin,
  type LessonKind,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { detectKind } from "./review-body.ts";

/**
 * The example recall card (#528): the sentence question, the reveal and
 * the token-translator answer with the translation.
 *
 * The `due-examples` preset injects due example SRS cards and pushes
 * everything else out, so the lesson consists of example recall cards
 * only — the first card is the screen.
 *
 * Issue #822 re-centered this card: a flex-grow leftover pinned the
 * sentence to the top edge and the reveal button to the bottom one; the
 * capture shows the centered question/answer group.
 */
export const lessonExampleRecallScenario: ShotScenario = {
  ...descriptors["lesson-example-recall"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-example-recall");
    const seen: LessonKind[] = [];
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    // The prefetch and the card render can resolve one chunk at the same
    // time. The loader waits out the winner's fetch, so the FIRST card
    // shows its sentence — no walk past an «unavailable» card (uwuwu#2083).
    // Wait for the card first: an absent notice means nothing until the
    // card has actually rendered.
    await page
      .getByTestId("lesson-example-ja")
      .waitFor({ state: "visible", timeout: 45_000 });
    await expect(page.getByTestId("lesson-example-unavailable")).toBeHidden();

    // The walk's own detector names the card: the example reveal marker
    // is the row source of the kind, not a borrowed `normal`/`quiz`.
    const kind = await detectKind(page);
    seen.push(kind);
    console.log(`[shots] card 1: kind ${kind}`);

    await page.waitForTimeout(900);
    await sink.shot("example-question", { marker: "lesson-example-reveal" });

    await page.getByTestId("lesson-example-reveal").click({ timeout: 10_000 });
    // The token translator resolves asynchronously.
    await page.waitForTimeout(2_000);
    await sink.shot("example-answer", { marker: "lesson-example-sentence" });

    const questionShown = await page
      .getByTestId("lesson-example-sentence")
      .isVisible()
      .catch(() => false);
    expect(questionShown, "the token-translated sentence must render").toBe(
      true,
    );
    expectPinnedHand(seen, pin.expect);
  },
};
