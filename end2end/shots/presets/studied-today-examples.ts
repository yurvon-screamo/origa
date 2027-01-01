import { skipOnboarding } from "../../helpers/navigation.ts";
import { isOnboardingShown } from "../../helpers/onboarding.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import type { PresetContext } from "./index.ts";

const day = 24 * 60 * 60 * 1000;

const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

/** The three example cards of uwuwu#3488, one chunk each. */
export const STUDIED_EXAMPLE_CARDS: Array<{
  id: string;
  word: string;
  sentenceId: number;
}> = [
  { id: "01JCAX86C980JDZAC4AHN7CP3Z", word: "深い", sentenceId: 16766 },
  { id: "01JCAX86C980JDZAC4AHN7CP4Z", word: "間違い", sentenceId: 11715 },
  { id: "01JCAX86C980JDZAC4AHN7CP5Z", word: "首相", sentenceId: 7384 },
];

/**
 * An otherwise empty profile whose only cards are example cards
 * reviewed today: the home «Изучали сегодня» list shows them.
 *
 * Same wire shape as `due-examples`; the review date is now and the
 * next review is a month ahead, so the cards are studied, not due.
 */
export async function studiedTodayExamples(
  context: PresetContext,
): Promise<void> {
  if (await isOnboardingShown(context.page)) {
    await skipOnboarding(context.page);
  }

  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, object> };
  };
  const cards = ((user.knowledge_set ??= {}).study_cards ??= {});

  const now = Date.now();
  const stamp = iso(now);
  for (const example of STUDIED_EXAMPLE_CARDS) {
    cards[example.id] = {
      card_id: example.id,
      card: {
        Example: { word: example.word, sentence_id: example.sentenceId },
      },
      memory_history: {
        current_state: {
          stability: { value: 6.0 },
          difficulty: { value: 5.0 },
          next_review_date: iso(now + 30 * day),
          card_state: "Review",
        },
        reps: 3,
        lapses: 0,
        easy_count: 0,
        good_count: 3,
        last_review_date: stamp,
        last_rating: "Good",
        consecutive_again: 0,
        ghost: null,
        marked_known_at: null,
      },
      is_favorite: false,
      perfect_streak_since_known: 0,
      favorite_changed_at: null,
    };
  }

  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
}
