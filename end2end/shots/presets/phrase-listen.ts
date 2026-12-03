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

/**
 * A review date of its own per phrase: the lesson orders cards by date,
 * and the pair must keep its places on every profile.
 */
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
    reps?: number;
  } | null;
}

/**
 * A due-vocabulary core plus two due phrase cards.
 *
 * `generate_phrase_quiz` needs a second Phrase card with a different
 * answer as a distractor; `add_phrases` needs a non-empty lesson core.
 * `dueWords` supplies the core, this preset supplies the pair. The pair
 * sits where the hand layout puts the due phrases of the tail; that place
 * follows from the hand size, which is the same on every profile because
 * `dueWords` picks its slice by word text. Alone in the tail, the pair
 * sits at about a third of the hand — deep enough to need the wide window.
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

  // Keep the seeded pair as the only phrases the lesson can draw. Every
  // other phrase card — the imported corpus ones, the new ones included —
  // waits until 2099: corpus phrases enter as new cards in the order of
  // their card ids, which differ per profile, and the hand would not be
  // the same on desktop and mobile.
  const seededIds = new Set<string>(PHRASES.map((phrase) => phrase.cardId));
  for (const [id, card] of Object.entries(cards)) {
    if (Object.keys(card.card ?? {})[0] !== "Phrase" || seededIds.has(id)) {
      continue;
    }
    const history = (card.memory_history ??= {});
    history.current_state ??= {};
    history.current_state.next_review_date = "2099-01-01T00:00:00Z";
    history.current_state.card_state = "Review";
    history.reps ??= 2;
    history.last_review_date ??= stamp;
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
