import type { Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import {
  expectPinnedHand,
  pinnedLessonRoute,
  type LessonKind,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import {
  ADVANCES,
  PHRASE_LISTEN_MARKER,
  QUESTION_MARKERS,
  REVEALS,
  clickFirstVisible,
} from "./review-body.ts";

/**
 * A phrase card in the listen mode — the audio player is the
 * discriminator.
 *
 * The `phrase-listen` preset makes two due phrases with different
 * answers; after the lesson loads their details, the lesson randomizer
 * deals the listen view to a review phrase in most draws. The hand is
 * pinned (`/lesson?seed=`): one walk meets the player, and a hand that
 * never does fails as a drift (no rerolls). The walk is the scenario's
 * own — the shared one waits out every missing marker, and a phrase sits
 * deep in the hand (the layout places it, not the draw).
 */

/** The settle time before a card is probed: the card mounts a moment after the advance click. */
const CARD_SETTLE_MS = 700;

async function visible(page: Page, selector: string): Promise<boolean> {
  return await page
    .locator(selector)
    .first()
    .isVisible()
    .catch(() => false);
}

/** The kind of the mounted card, probed without waiting. */
async function kindOnScreen(page: Page): Promise<LessonKind> {
  if (await visible(page, PHRASE_LISTEN_MARKER)) return "phrase-listen";
  for (const [kind, selector] of QUESTION_MARKERS) {
    if (kind !== "quiz" && (await visible(page, selector))) return kind;
  }
  for (const [kind, selector] of QUESTION_MARKERS) {
    if (kind === "quiz" && (await visible(page, selector))) return kind;
  }
  return "unknown";
}

export const lessonPhraseListenScenario: ShotScenario = {
  ...descriptors["lesson-phrase-listen"],
  async run({ page }, sink) {
    const pin = this.lessonSeed;
    if (pin === undefined) {
      throw new Error("lesson-phrase-listen requires a lesson pin");
    }
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    const seen: LessonKind[] = [];
    for (let card = 1; card <= pin.expect.withinCards; card += 1) {
      await page.waitForTimeout(CARD_SETTLE_MS);
      if (await visible(page, '[data-testid="lesson-complete-screen"]')) break;
      const kind = await kindOnScreen(page);
      seen.push(kind);
      console.log(`[shots] card ${card}: kind ${kind}`);
      if (kind === "phrase-listen") {
        await sink.shot("phrase-listen-question", { marker: "lesson-page" });
        break;
      }
      // The writing card reveals by drawing strokes — no walk gets past it.
      if (kind === "writing") break;
      const revealed = await clickFirstVisible(page, REVEALS, 3_000).catch(
        () => null,
      );
      const advanced = revealed
        ? await clickFirstVisible(page, ADVANCES, 3_000).catch(() => null)
        : await clickFirstVisible(page, ADVANCES, 2_000).catch(() => null);
      if (!advanced) break;
    }
    expectPinnedHand(seen, pin.expect);
  },
};
