import type { Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import type { ShotScenario } from "../scenario.ts";

const CARD_BUDGET = 30;
const REROLL_BUDGET = 4;
const POLL_MS = 250;
const CARD_SETTLE_MS = 5_000;

const COMPLETE_ID = "lesson-complete-screen";
const WRITING_CSS = "canvas.kanji-drawing-canvas";

const REVEAL_IDS = [
  "lesson-show-answer-btn",
  "quiz-option-0",
  "yesno-no-btn",
  "audio-recall-reveal-btn",
  "lesson-example-reveal",
  "counter-binding-show-answer-btn",
];

/** Same order as the shared walk: next first, then per-kind answers. */
const ADVANCE_IDS = [
  "lesson-card-next-btn",
  "quiz-submit-btn",
  "lesson-rating-btn-again",
  "lesson-phrase-rating-understood",
  "lesson-phrase-rating-did-not-understand",
  "audio-recall-know-btn",
  "lesson-example-understood",
  "lesson-example-next",
];

async function immediate(page: Page, testId: string): Promise<boolean> {
  return page
    .getByTestId(testId)
    .first()
    .isVisible()
    .catch(() => false);
}

async function firstPresent(page: Page, ids: string[]): Promise<string | null> {
  for (const id of ids) {
    if (await immediate(page, id)) return id;
  }
  return null;
}

async function playerOnScreen(page: Page): Promise<boolean> {
  const player = page.getByTestId("phrase-audio-player").first();
  if (!(await player.isVisible().catch(() => false))) return false;
  const prompt = await page
    .getByText("Выберите правильный ответ:", { exact: false })
    .first()
    .isVisible()
    .catch(() => false);
  if (!prompt) return false;
  // A stale audio node can survive a card transition: it must actually
  // occupy the viewport, not just stay attached.
  return player
    .evaluate((element) => {
      const rect = element.getBoundingClientRect();
      return (
        rect.height > 0 && rect.top >= 0 && rect.bottom <= window.innerHeight
      );
    })
    .catch(() => false);
}

async function clickId(page: Page, id: string): Promise<boolean> {
  try {
    await page.getByTestId(id).first().click({ timeout: 5_000 });
    return true;
  } catch {
    return false;
  }
}

/**
 * A phrase card in the listen mode — the audio player is the discriminator.
 *
 * The shared walk is too slow here: it waits out the full control timeout
 * on every absent id, so one lesson exceeds the spec timeout. This walk
 * probes controls with immediate visibility checks instead, and restores
 * the whole preset snapshot (words and phrases) between attempts — the
 * walk rates cards, which moves them out of `due`.
 */
export const lessonPhraseListenScenario: ShotScenario = {
  ...descriptors["lesson-phrase-listen"],
  async run({ page }, sink) {
    await page.goto("/lesson");
    const initial = await readStoredUser(page);
    const pristine = initial.value;

    for (let attempt = 0; attempt < REROLL_BUDGET; attempt++) {
      if (attempt > 0) {
        const user = JSON.parse(pristine) as {
          knowledge_set?: {
            study_cards?: Record<
              string,
              { memory_history?: { last_review_date?: string | null } | null }
            >;
          };
        };
        const stamp = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
        for (const card of Object.values(
          user.knowledge_set?.study_cards ?? {},
        )) {
          if (card.memory_history) card.memory_history.last_review_date = stamp;
        }
        const stored = await readStoredUser(page);
        await writeStoredUser(page, stored.key, JSON.stringify(user));
      }
      await page.goto("/lesson");
      let walked = 0;
      let advanced = true;
      while (walked < CARD_BUDGET && advanced) {
        advanced = false;
        const deadline = Date.now() + CARD_SETTLE_MS;
        while (Date.now() < deadline) {
          if (await playerOnScreen(page)) {
            await page.waitForTimeout(700);
            if (await playerOnScreen(page)) {
              await sink.shot("phrase-listen-question", {
                marker: "lesson-page",
              });
              return;
            }
          }
          if (await immediate(page, COMPLETE_ID)) break;
          if (
            await page
              .locator(WRITING_CSS)
              .first()
              .isVisible()
              .catch(() => false)
          ) {
            break;
          }
          const reveal = await firstPresent(page, REVEAL_IDS);
          if (!reveal) {
            await page.waitForTimeout(POLL_MS);
            continue;
          }
          if (!(await clickId(page, reveal))) break;
          const advanceDeadline = Date.now() + CARD_SETTLE_MS;
          let advance: string | null = null;
          while (Date.now() < advanceDeadline && !advance) {
            advance = await firstPresent(page, ADVANCE_IDS);
            if (!advance) await page.waitForTimeout(POLL_MS);
          }
          if (!advance || !(await clickId(page, advance))) break;
          walked += 1;
          advanced = true;
          break;
        }
      }
      console.log(
        `[shots] phrase-listen attempt ${attempt + 1}: walked ${walked} cards, no listen view`,
      );
    }
    throw new Error("no phrase-listen view in the bounded reroll budget");
  },
};
