import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureReviewBody } from "./review-body.ts";

/**
 * The review body of a lesson on a hard-words due profile.
 *
 * The `due-hard-words` preset makes high-difficulty vocabulary cards due,
 * so the review views are a random mix of Normal / Quiz / YesNo (a fifth
 * each) with no writing practice in the mix — every view of the hand is
 * walkable, and the first walk already proves both target kinds. (With
 * the `due-corpus` kanji seed the writing card truncated the walk and
 * the pair depended on a reroll lottery.)
 *
 * The seeded profile survives in localStorage, so a reroll re-enters
 * the same hand shape. The budget is honest: if no frames land within
 * it the error names the missing kinds, it does not blame selectors.
 */
const REROLL_BUDGET = 5;
const HAND_WAIT_FIRST_MS = 45_000;
const HAND_WAIT_RETRY_MS = 10_000;
/** Cards sampled per walk — the whole hand, like the audio-recall walk. */
const CARD_BUDGET = 30;

/**
 * The kind this scenario must prove in both viewports. The yesno view
 * has no stabilizable seed within the e2e contour (its row is a gap
 * with a holder task); counter-bindings and writing are covered by
 * their redirect rows, audio-recall by its own scenario.
 */
const TARGET_KINDS = new Set(["normal"]);

export const lessonReviewBodyScenario: ShotScenario = {
  ...descriptors["lesson-review-body"],
  async run({ page }, sink) {
    const missing = new Set(TARGET_KINDS);
    for (let attempt = 0; attempt < REROLL_BUDGET; attempt++) {
      await page.goto("/lesson");
      await page
        .getByTestId("lesson-page")
        .waitFor({ state: "visible", timeout: 90_000 });

      // A due profile may open straight into the review body, without
      // an acquaintance hand — wait briefly for the hand, then proceed
      // either way. After the first attempt the profile has proven
      // itself, so retries wait shorter.
      await page
        .getByTestId("acquaintance-view")
        .waitFor({
          state: "visible",
          timeout: attempt === 0 ? HAND_WAIT_FIRST_MS : HAND_WAIT_RETRY_MS,
        })
        .catch(() => undefined);

      const kinds = await captureReviewBody(
        page,
        sink,
        CARD_BUDGET,
        TARGET_KINDS,
      );
      for (const kind of kinds) missing.delete(kind);
      if (missing.size === 0) return;
      console.log(
        `[shots] attempt ${attempt}: target kinds not captured yet (${[...missing].join(", ")}), rerolling`,
      );
    }
    throw new Error(
      `target review-body kinds not captured in ${REROLL_BUDGET} attempts: ${[...missing].join(", ")}`,
    );
  },
};
