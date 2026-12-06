import { skipOnboarding } from "../../helpers/navigation.ts";
import { isOnboardingShown } from "../../helpers/onboarding.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import type { PresetContext } from "./index.ts";

const day = 24 * 60 * 60 * 1000;

const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

/** The verb whose view a card-forms scenario orders (読む — «читать»). */
export const WORD_CARD_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GH";
/** The known rule ～ます (format map Verb) used by mutation and quiz. */
export const GRAMMAR_CARD_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GJ";
export const RULE_ID = "01G00000000000000024000000";

/**
 * A reviewed card at the given due date; the bumped `last_review_date`
 * makes the local seed win the LWW merge against the server snapshot.
 */
function reviewMemory(dueAt: number, stamp: string) {
  return {
    current_state: {
      stability: { value: 30.0 },
      difficulty: { value: 5.0 },
      next_review_date: iso(dueAt),
      card_state: "Review",
    },
    reps: 5,
    lapses: 0,
    easy_count: 0,
    good_count: 5,
    last_review_date: stamp,
    last_rating: "Good",
    consecutive_again: 0,
    ghost: null,
    marked_known_at: null,
  };
}

/**
 * Seeds one known verb and one known grammar rule into an otherwise
 * empty profile. Exactly one of them is due: the due card is the whole
 * review body, the other only feeds the generator (mutation pool or
 * grammar quiz options), so a pinned seed fixes one view on both
 * viewports.
 */
export async function seedGrammarWordProfile(
  context: PresetContext,
  due: "word" | "grammar",
): Promise<void> {
  if (await isOnboardingShown(context.page)) {
    await skipOnboarding(context.page);
  }

  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, unknown> };
  };
  user.knowledge_set ??= {};
  const cards = (user.knowledge_set.study_cards ??= {});
  const now = Date.now();
  const stamp = iso(now);
  const dueDate = now - day;
  const pushedDate = now + 30 * day;

  cards[WORD_CARD_ID] = {
    card_id: WORD_CARD_ID,
    card: {
      Vocabulary: {
        word: { text: "読む" },
        reverse_side: { text: "читать" },
        pos: "Verb",
        tokens: null,
      },
    },
    memory_history: reviewMemory(
      due === "word" ? dueDate : pushedDate,
      stamp,
    ),
    is_favorite: false,
    perfect_streak_since_known: 0,
    favorite_changed_at: null,
  };
  cards[GRAMMAR_CARD_ID] = {
    card_id: GRAMMAR_CARD_ID,
    card: { Grammar: { rule_id: RULE_ID } },
    memory_history: reviewMemory(
      due === "grammar" ? dueDate : pushedDate,
      stamp,
    ),
    is_favorite: false,
    perfect_streak_since_known: 0,
    favorite_changed_at: null,
  };

  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
}
