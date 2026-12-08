import type { Page } from "@playwright/test";

import { readStoredUser, writeStoredUser } from "../seed.ts";
import { dueWords } from "./due-words.ts";
import type { PresetContext } from "./index.ts";

const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

/** Two real corpus phrases with distinct Russian answers (chunk p0000). */
const PHRASES = [
  {
    cardId: "01JQ0000000000000000000001",
    phraseId: "00000000000011FR8YW9DXRPTJ",
  },
  {
    cardId: "01JQ0000000000000000000002",
    phraseId: "0000000000003TJXKAQM1NCC1C",
  },
] as const;

const PHRASE_REVIEW_DATES = [
  "2020-01-01T00:00:00Z",
  "2020-01-03T00:00:00Z",
] as const;

const PAIRED_CARD_IDS = new Set<string>(PHRASES.map((p) => p.cardId));
const FUTURE_REVIEW_DATE = "2099-01-01T00:00:00Z";

interface SeedCard {
  card_id?: string;
  card?: Record<string, unknown>;
  memory_history?: {
    current_state?: Record<string, unknown> | null;
    last_review_date?: string | null;
  } | null;
}

interface StoredKnowledge {
  knowledge_set?: { study_cards?: Record<string, SeedCard> };
}

/** Phrase cards outside the pair that are still new or due. */
function loosePhraseCards(cards: Record<string, SeedCard>): string[] {
  return Object.entries(cards)
    .filter(([id, card]) => {
      if (PAIRED_CARD_IDS.has(id)) return false;
      if (Object.keys(card.card ?? {})[0] !== "Phrase") return false;
      const state = card.memory_history?.current_state;
      if (state === null || state === undefined) return true;
      const next = state.next_review_date;
      return typeof next !== "string" || Date.parse(next) <= Date.now();
    })
    .map(([id]) => id);
}

/**
 * Proves the seed, not the preset's own memory: record the phrase cards
 * as they are in IndexedDB after the final reload. Both the preset and
 * the scenario call it, so a lesson opened from a stale or partial seed
 * fails before its frames are taken.
 */
export async function assertNoLoosePhraseCards(page: Page): Promise<void> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as StoredKnowledge;
  const loose = loosePhraseCards(user.knowledge_set?.study_cards ?? {});
  if (loose.length > 0) {
    throw new Error(
      `phrase-listen: ${loose.length} phrase card(s) outside the pair are new or due: ${loose.join(", ")}`,
    );
  }
}

/**
 * A due-vocabulary core plus two due phrase cards.
 *
 * `generate_phrase_quiz` needs a second Phrase card with a different
 * answer as a distractor; `add_phrases` needs a non-empty lesson core.
 * `dueWords` supplies the core, this preset supplies the pair.
 *
 * Every corpus phrase outside the pair is moved into the future with a
 * review state and a fresh LWW stamp. `add_phrases` otherwise takes new
 * and due phrases as a tail whose membership depends on the profile's
 * loaded chunks; that tail used to move the pair from the 8th card on
 * one profile to the 12th on another. With no loose phrases the pair is
 * the only phrase hand the lesson builder can deal.
 */
export async function phraseListen(context: PresetContext): Promise<void> {
  await dueWords(context);

  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as StoredKnowledge;
  user.knowledge_set ??= {};
  const cards = (user.knowledge_set.study_cards ??= {});
  const stamp = iso(Date.now());

  const before = loosePhraseCards(cards).length;
  for (const [id, card] of Object.entries(cards)) {
    if (PAIRED_CARD_IDS.has(id)) continue;
    if (Object.keys(card.card ?? {})[0] !== "Phrase") continue;
    card.memory_history = {
      ...card.memory_history,
      current_state: {
        stability: { value: 6.0 },
        difficulty: { value: 5.0 },
        next_review_date: FUTURE_REVIEW_DATE,
        card_state: "Review",
      },
      last_review_date: stamp,
    };
  }

  for (const [index, phrase] of PHRASES.entries()) {
    const reviewDate = PHRASE_REVIEW_DATES[index];
    cards[phrase.cardId] = {
      card_id: phrase.cardId,
      card: { Phrase: { phrase_id: phrase.phraseId } },
      memory_history: {
        current_state: {
          stability: { value: 6.0 },
          difficulty: { value: 5.0 },
          // A date of its own: the lesson orders cards by date, so the
          // two phrases keep their places on every profile.
          next_review_date: reviewDate,
          card_state: "Review",
        },
        reps: 2,
        lapses: 0,
        easy_count: 0,
        good_count: 2,
        last_review_date: stamp,
        last_rating: "Good",
        consecutive_again: 0,
      },
    } as SeedCard;
  }

  const started = Date.now();
  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
  await assertNoLoosePhraseCards(context.page);
  console.log(
    `[shots] phrase-listen: loose phrase cards ${before} → 0; reload ${Date.now() - started} ms`,
  );
}
