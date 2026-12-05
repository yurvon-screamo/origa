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

interface SeedCard {
  card_id?: string;
  card?: Record<string, unknown>;
  memory_history?: {
    current_state?: Record<string, unknown> | null;
    last_review_date?: string | null;
  } | null;
}

/**
 * A due-vocabulary core plus two due phrase cards.
 *
 * `generate_phrase_quiz` needs a second Phrase card with a different
 * answer as a distractor; `add_phrases` needs a non-empty lesson core.
 * `dueWords` supplies the core, this preset supplies the pair.
 *
 * Known limit: the pair is not at the same place on two profiles. The
 * corpus phrases that are still new cards (no review state yet) may
 * enter the lesson as new no-anchor phrases — which of them do depends
 * on the profile — and the size of that tail moves the pair (measured:
 * the listen view on the 8th card on one profile, on the 12th on
 * another). The scenario therefore pins the kind by a wide window, not
 * by the seed.
 */
export async function phraseListen(context: PresetContext): Promise<void> {
  await dueWords(context);

  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, SeedCard> };
  };
  user.knowledge_set ??= {};
  const cards = (user.knowledge_set.study_cards ??= {});
  const stamp = iso(Date.now());

  // Corpus phrases that already have a review state wait until 2099: no
  // anchored picker may choose a phrase without a known distinct
  // translation. The new ones are left as they are (known limit above).
  const seededIds = new Set<string>(PHRASES.map((phrase) => phrase.cardId));
  for (const [id, card] of Object.entries(cards)) {
    if (Object.keys(card.card ?? {})[0] !== "Phrase" || seededIds.has(id)) {
      continue;
    }
    const state = card.memory_history?.current_state as
      | { next_review_date?: string }
      | undefined;
    if (state) state.next_review_date = "2099-01-01T00:00:00Z";
  }

  for (const phrase of PHRASES) {
    const reviewDate = PHRASE_REVIEW_DATES[PHRASES.indexOf(phrase)];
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

  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
}
