import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureReviewBody } from "./review-body.ts";

/**
 * The review body of a lesson on a hard-words due profile.
 *
 * The `due-hard-words` preset makes high-difficulty vocabulary cards due,
 * so the review views are a random mix of Normal / Quiz / YesNo /
 * AudioRecall / Reversed (plus the example companions) with no writing
 * practice in the mix — every view of the hand is walkable. Yesno is
 * rare in the mix (~2% of hand cards measured), so the pair is a
 * lottery the reroll budget cannot guarantee — hence the gap row with
 * holder uwuwu#1854. (With the `due-corpus` kanji seed the writing
 * card truncated the walk instead.)
 *
 * The seeded profile survives in localStorage, so a reroll re-enters
 * the same hand shape. The budget is honest: if a target kind is not
 * captured within it the error names the missing kinds, it does not
 * blame selectors.
 */
const REROLL_BUDGET = 5;
const HAND_WAIT_FIRST_MS = 45_000;
const HAND_WAIT_RETRY_MS = 10_000;
/** Cards sampled per walk — the first 30 of the hand (spec-timeout bound; a full hand is 55-69 cards). */
const CARD_BUDGET = 30;

/**
 * The kind this scenario must prove in both viewports. The yesno view
 * is a lottery, not a target: measured 2 in 86 hand cards (~2%) over
 * 30-card bounded walks (no walk reached the hand end), and the kanji
 * seed truncates on writing — so the desktop+mobile pair is not
 * guaranteed within the reroll budget. Its row is a gap with holder
 * uwuwu#1854 (deterministic seeding is the owner's decision).
 * Counter-bindings and writing are covered by their redirect rows,
 * audio-recall by its own scenario.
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
