import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import {
  expectPinnedHand,
  pinnedLessonRoute,
  requiredExpect,
  requiredPin,
  type LessonKind,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { detectKind } from "./review-body-detection.ts";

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
    const order = requiredExpect(pin, "lesson-example-recall");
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
    // The sentence slot mounts before the token translator resolves:
    // its outer span is visible while the inside still shows the
    // "Загрузка словарей…" spinner — a frame taken after a blind pause
    // proves a placeholder, not the screen. Wait the spinner out
    // inside the sentence span, then insist on the rendered tokens:
    // absence of the spinner alone also passes on the plain fallback.
    // The spinner budget sits above the product dictionary budget
    // (30 s) so an expired warm-up fails on the token gate below.
    // A raw CSS selector is sanctioned here: the tokens carry no
    // data-testid.
    const sentence = page.getByTestId("lesson-example-sentence");
    // Anchor the span first: until it mounts, the nested spinner
    // locator matches nothing and the count gate would pass vacuously
    // without spending any of its budget.
    await expect(sentence).toBeVisible({ timeout: 30_000 });
    await expect(sentence.getByTestId("translator-dict-loading")).toHaveCount(
      0,
      { timeout: 45_000 },
    );
    await expect(
      sentence.locator(".token-word, .token-plain").first(),
    ).toBeVisible({ timeout: 30_000 });
    await sink.shot("example-answer", { marker: "lesson-example-sentence" });

    const questionShown = await page
      .getByTestId("lesson-example-sentence")
      .isVisible()
      .catch(() => false);
    expect(questionShown, "the token-translated sentence must render").toBe(
      true,
    );
    expectPinnedHand(seen, order, "lesson-example-recall");
  },
};
