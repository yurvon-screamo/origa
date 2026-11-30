import { descriptors } from "../catalog.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import type { ShotScenario } from "../scenario.ts";
import { walkLessonCards } from "./lesson-view-walk.ts";

const CARD_BUDGET = 30;
const CONTROL_TIMEOUT = 4_000;
const REROLL_BUDGET = 4;
const PHRASE_CARD_IDS = [
  "01JQ0000000000000000000001",
  "01JQ0000000000000000000002",
];

interface SeedCard {
  memory_history?: {
    current_state?: { next_review_date?: string } | null;
    last_review_date?: string | null;
  } | null;
}

/**
 * A phrase card in the listen mode — the audio player is the discriminator.
 *
 * A `Normal` showing is rated by the shared walk, which moves its phrase
 * out of `due`; between attempts the two seeded phrases are put back due
 * with a fresh LWW timestamp so every attempt gets a new view sample.
 */
export const lessonPhraseListenScenario: ShotScenario = {
  ...descriptors["lesson-phrase-listen"],
  async run({ page }, sink) {
    for (let attempt = 0; attempt < REROLL_BUDGET; attempt++) {
      if (attempt > 0) {
        const stored = await readStoredUser(page);
        const user = JSON.parse(stored.value) as {
          knowledge_set?: { study_cards?: Record<string, SeedCard> };
        };
        const stamp = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
        let reseeded = 0;
        for (const id of PHRASE_CARD_IDS) {
          const card = user.knowledge_set?.study_cards?.[id];
          const state = card?.memory_history?.current_state;
          if (!card?.memory_history || !state) continue;
          state.next_review_date = "2020-01-01T00:00:00Z";
          card.memory_history.last_review_date = stamp;
          reseeded += 1;
        }
        if (reseeded !== PHRASE_CARD_IDS.length) {
          throw new Error("phrase-listen: seeded phrases missing from deck");
        }
        await writeStoredUser(page, stored.key, JSON.stringify(user));
      }
      await page.goto("/lesson");
      const found = await walkLessonCards(
        page,
        async (walkPage) => {
          const player = walkPage.getByTestId("phrase-audio-player");
          if (!(await player.isVisible())) return false;
          await walkPage.waitForTimeout(700);
          await sink.shot("phrase-listen-question", { marker: "lesson-page" });
          return true;
        },
        CARD_BUDGET,
        CONTROL_TIMEOUT,
      );
      if (found) return;
    }
    throw new Error("no phrase-listen view in the bounded reroll budget");
  },
};
