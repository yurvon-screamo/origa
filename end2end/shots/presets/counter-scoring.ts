import { readStoredUser, writeStoredUser } from "../seed.ts";
import type { PresetContext } from "./index.ts";

/** A valid ULID — the key and `card_id` of the seeded counter card. */
const COUNTER_CARD_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GE";

/**
 * A set id that is NOT an onboarding terminal marker.
 *
 * The onboarding page jumps to the scoring step whenever `imported_sets`
 * is non-empty, but redirects to /home when it holds the completion or
 * skip sentinel. This marker keeps the route on the scoring step.
 */
const RESUMED_SET_ID = "__counter_scoring_preset__";

/**
 * The scoring step with one new counter card (つ) in the queue.
 *
 * The scoring queue is built from the new cards of the knowledge set and
 * sorted by `CardType::sort_order` (Counter is last). Importing the whole
 * N5 corpus and clicking «Не знаю» through every preceding card only
 * walked to a state the data can order directly: a fresh corpus with a
 * single counter card opens on that card. The scenario still asserts the
 * tag and the card markup — only the 2500-click walk is gone.
 *
 * The card needs no binding memories: it is new, and the counter registry
 * supplies the suffix gloss on render. `memory_history: {}` is the
 * all-defaults shape the domain deserializes as "new" — `null` would
 * invalidate the whole user record.
 */
export async function counterScoring(context: PresetContext): Promise<void> {
  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as {
    imported_sets?: string[];
    knowledge_set?: { study_cards?: Record<string, unknown> };
  };
  user.imported_sets = [RESUMED_SET_ID];
  user.knowledge_set ??= {};
  user.knowledge_set.study_cards = {
    [COUNTER_CARD_ID]: {
      card_id: COUNTER_CARD_ID,
      card: {
        Counter: {
          suffix: "つ",
          bindings: [],
        },
      },
      memory_history: {},
      is_favorite: false,
      perfect_streak_since_known: 0,
      favorite_changed_at: null,
    },
  };

  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  // The reload re-reads the local record: the mount sync merges it with
  // the (empty) server snapshot and the seeded cards survive. The
  // scenario then opens /onboarding, which resumes at the scoring step
  // because a set is marked imported.
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/onboarding$/, { timeout: 120_000 });
}
