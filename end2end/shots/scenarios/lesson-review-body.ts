import { descriptors } from "../inventory.generated.ts";
import { pinnedLessonRoute, requiredExpect, requiredPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureReviewBody } from "./review-body.ts";

/**
 * The review body of a lesson on a hard-words due profile.
 *
 * The `due-hard-words` preset makes high-difficulty vocabulary cards due,
 * so every review view of the hand is walkable (Normal / Quiz / YesNo /
 * AudioRecall / Reversed, plus the example companions) — no writing
 * practice in the mix. Which view a card gets is the lesson randomizer's
 * draw, and yesno is rare (~2–5% of the hand cards): a reroll budget could
 * not guarantee the desktop+mobile pair. The hand is pinned instead —
 * `/lesson?seed=` fixes it, the walk goes on until the yesno frame and
 * the normal frame are both in, and a hand that never dealt yesno fails
 * as a drift (no rerolls).
 */
const PIN_GOALS: ReadonlySet<string> = new Set(["normal"]);

export const lessonReviewBodyScenario: ShotScenario = {
  ...descriptors["lesson-review-body"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-review-body");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    // A due profile may open straight into the review body, without
    // an acquaintance hand — wait briefly, then proceed either way.
    await page
      .getByTestId("acquaintance-view")
      .waitFor({ state: "visible", timeout: 45_000 })
      .catch(() => undefined);

    await captureReviewBody(page, sink, {
      scenarioId: "lesson-review-body",
      expect: requiredExpect(pin, "lesson-review-body"),
      goals: PIN_GOALS,
    });
  },
};
