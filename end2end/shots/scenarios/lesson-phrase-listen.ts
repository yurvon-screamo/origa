import type { Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import {
  expectPinnedHand,
  pinnedLessonRoute,
  requiredPin,
  type LessonKind,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import {
  ADVANCES,
  REVEALS,
  clickFirstVisible,
  detectKindNow,
} from "./review-body.ts";

/**
 * A phrase card in the listen mode — the audio player is the
 * discriminator.
 *
 * The `phrase-listen` preset makes two due phrases with different
 * answers and keeps every other phrase out of the lesson; after the
 * lesson loads their details, the lesson randomizer deals the listen
 * view to a review phrase in most draws. The hand is pinned
 * (`/lesson?seed=`): one walk meets the player, and a hand that never
 * does fails as a drift (no rerolls). The walk is the scenario's own —
 * the shared one waits out every missing marker, and a phrase sits deep
 * in the hand (the layout places it, not the draw).
 */

/** The settle time before a fresh card is probed: it mounts a moment after the advance click. */
const CARD_SETTLE_MS = 700;
/** Probes for a card that has not named itself yet: an unmounted card reads "unknown". */
const UNKNOWN_PROBES = 3;

async function visible(page: Page, selector: string): Promise<boolean> {
  return await page
    .locator(selector)
    .first()
    .isVisible()
    .catch(() => false);
}

/** The kind of the mounted card; "unknown" only after the card had time to mount. */
async function settledKind(page: Page): Promise<LessonKind> {
  let kind: LessonKind = "unknown";
  for (let probe = 0; probe < UNKNOWN_PROBES; probe += 1) {
    await page.waitForTimeout(CARD_SETTLE_MS);
    kind = await detectKindNow(page);
    if (kind !== "unknown") return kind;
  }
  return kind;
}

/** The spinner of the player button while the audio is loading or playing. */
const PLAYER_SPINNER = '[data-testid="phrase-audio-player"] .animate-spin';

/**
 * Brings the player to its idle face — the play button. The phrase audio
 * plays on mount; a headless browser may never start it, and then the
 * button stays a spinner: a pause on audio that never started fires no
 * event. The player also settles on a failed source, so the element is
 * pointed at one — the frame needs the face of the player, not its sound.
 */
async function settlePlayer(page: Page): Promise<void> {
  const spinner = page.locator(PLAYER_SPINNER);
  await spinner
    .waitFor({ state: "detached", timeout: 20_000 })
    .catch(() => undefined);
  if (!(await spinner.isVisible().catch(() => false))) return;
  await page.evaluate(() =>
    document.querySelectorAll("audio").forEach((audio) => {
      audio.pause();
      audio.setAttribute("src", "data:,");
      audio.load();
    }),
  );
  await spinner
    .waitFor({ state: "detached", timeout: 5_000 })
    .catch(() => undefined);
}

export const lessonPhraseListenScenario: ShotScenario = {
  ...descriptors["lesson-phrase-listen"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-phrase-listen");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    const seen: LessonKind[] = [];
    for (let card = 1; card <= pin.expect.withinCards; card += 1) {
      if (await visible(page, '[data-testid="lesson-complete-screen"]')) break;
      const kind = await settledKind(page);
      seen.push(kind);
      console.log(`[shots] card ${card}: kind ${kind}`);
      if (kind === "phrase-listen") {
        await settlePlayer(page);
        await sink.shot("phrase-listen-question", {
          marker: "phrase-audio-player",
        });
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
