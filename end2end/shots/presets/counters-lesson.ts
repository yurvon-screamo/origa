import { skipOnboarding } from "../../helpers/navigation.ts";
import { isOnboardingShown } from "../../helpers/onboarding.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import { dueMemory, type SeedCard } from "./counter-due.ts";
import type { PresetContext } from "./index.ts";

const day = 24 * 60 * 60 * 1000;

const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

/** Valid ULIDs for the injected cards. */
const COUNTER_CARD_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GE";
const VOCAB_CARD_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GF";

/** The bindings the pack will ask (numbers of the 本 registry). */
const BINDING_NUMBERS = [1, 2, 3, 0];

/**
 * A minimal profile with exactly two due cards (uwuwu#2487): one due
 * vocabulary word (猫) and one due counter (本) with a four-binding
 * pack. Every pre-existing card is pushed out of the way, so the home
 * debt reads exactly 2 and the lesson is the pair's walk — the four
 * counters of the task (debt, studied today, progress bar, passed)
 * become readable numbers instead of impressions.
 */
export async function countersLesson(context: PresetContext): Promise<void> {
  if (await isOnboardingShown(context.page)) {
    await skipOnboarding(context.page);
  }

  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, SeedCard> };
  };
  user.knowledge_set ??= {};
  const cards = (user.knowledge_set.study_cards ??= {});

  const now = Date.now();
  const stamp = iso(now);
  for (const card of Object.values(cards)) {
    const state = card?.memory_history?.current_state;
    if (!state) continue;
    state.next_review_date = iso(now + 30 * day);
    if (card.memory_history) card.memory_history.last_review_date = stamp;
  }

  // The seeded pair is due (next review yesterday) but was NOT studied
  // today: its last review stamp is yesterday, so the live
  // studied-today increment of identity (в) is measurable — neither
  // card may appear in the widget before the lesson (uwuwu#2487,
  // test-review Low). Pre-existing profile cards keep the `now` stamp
  // above (LWW ordering against the server copy).
  const yesterday = iso(now - day);
  const memory = dueMemory(now, yesterday);
  cards[COUNTER_CARD_ID] = {
    card_id: COUNTER_CARD_ID,
    card: {
      Counter: {
        suffix: "本",
        bindings: BINDING_NUMBERS.map((number) => ({ number, memory })),
      },
    },
    memory_history: memory,
    is_favorite: false,
    perfect_streak_since_known: 0,
    favorite_changed_at: null,
  };
  cards[VOCAB_CARD_ID] = {
    card_id: VOCAB_CARD_ID,
    card: {
      Vocabulary: {
        word: { text: "猫" },
        reverse_side: null,
        pos: null,
      },
    },
    memory_history: dueMemory(now, yesterday),
    is_favorite: false,
    perfect_streak_since_known: 0,
    favorite_changed_at: null,
  };

  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
}
