import { expect, type Page } from "@playwright/test";

import { LessonPage } from "../../pages/lesson.page.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The acquaintance slide of the lesson hand: the word slide with its
 * example sentence line (issue #528).
 *
 * The profile behind the screen has exactly one word (see the
 * `with-word` preset), so the hand is a single slide. The answer side
 * of an example card is a review-body view — it is proven by the
 * `lesson-example-recall` scenario, not here.
 */
export const lessonExampleScenario: ShotScenario = {
  ...descriptors["lesson-example"],
  async run({ page }, sink) {
    const lesson = new LessonPage(page);
    // The lesson route builds its own hand. (The old spec navigated
    // through a link named "Words" — the interface is in Russian, so
    // that wait never resolved: the spec had rotted unnoticed.)
    await page.goto("/lesson");
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await lesson.expectLessonVisible();

    // The hand shows several slides (kanji, word, grammar, counter).
    // Walk it to the word slide. The hand must be on screen first:
    // the lesson opens with a loading state, and a wait for a marker
    // during that load reads as absent.
    const hand = page.getByTestId("acquaintance-view");
    await hand.waitFor({ state: "visible", timeout: 90_000 });
    let shot = false;
    for (let index = 0; index < 12 && !shot; index++) {
      const wordSlide = page.getByTestId("acquaintance-word-slide");
      const visible = await wordSlide
        .waitFor({ state: "visible", timeout: index === 0 ? 30_000 : 8_000 })
        .then(() => true)
        .catch(() => false);
      if (visible) {
        // The example line loads from the CDN asynchronously; the
        // line IS the documented screen element, so the frame is
        // taken only when it is on the slide. A missing index fails
        // the wait loudly — a bare slide without the documented
        // element is not the screen and must not be captured.
        await page
          .getByTestId("lesson-word-example")
          .waitFor({ state: "visible", timeout: 15_000 });
        await page.waitForTimeout(1_500);
        await sink.shot("acquaintance-example", {
          marker: "lesson-word-example",
        });
        shot = true;
        break;
      }
      const next = page.getByTestId("acquaintance-next-btn");
      if (!(await next.isVisible().catch(() => false))) break;
      await next.click({ timeout: 3_000 }).catch(() => undefined);
      await page.waitForTimeout(700);
    }

    if (!shot) {
      // The lesson opens with a different view than the expectation
      // (the schedule of a fresh profile changed): report what IS on
      // screen, so the next reader of the log does not have to guess.
      console.log(
        "[shots] the lesson markers are not on screen, visible test ids:",
        JSON.stringify(await visibleTestIds(page)),
      );
    }
    expect(shot, "the word slide with the example line").toBe(true);
  },
};

/** The test ids the lesson page currently renders. */
async function visibleTestIds(page: Page): Promise<string[]> {
  return await page.evaluate(() =>
    Array.from(document.querySelectorAll("[data-testid]"))
      .map((element) => element.getAttribute("data-testid") ?? "")
      .filter(Boolean)
      .slice(0, 60),
  );
}
