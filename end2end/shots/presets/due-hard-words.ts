import { readStoredUser, writeStoredUser } from "../seed.ts";
import { onboarded } from "./onboarded.ts";
import type { PresetContext } from "./index.ts";

const day = 24 * 60 * 60 * 1000;
const DUE_LIMIT = 24;

const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

type MemoryState = {
  next_review_date?: string;
  stability?: { value?: number };
  difficulty?: { value?: number };
};

interface SeedCard {
  card?: { Vocabulary?: { word?: { text?: string } } } & Record<
    string,
    unknown
  >;
  memory_history?: {
    current_state?: MemoryState | null;
    last_review_date?: string | null;
  } | null;
}

type Cards = Record<string, SeedCard>;

function isVocabulary(card: SeedCard | undefined): boolean {
  return Object.keys(card?.card ?? {})[0] === "Vocabulary";
}

/**
 * High-difficulty memory: difficulty above the threshold with stability
 * below the cap (`is_high_difficulty`), so the review generator deals
 * recognition formats — Normal / Quiz / YesNo — and never the writing
 * practice (a kanji-review-only view the capture walk cannot advance
 * past, uwuwu#1768).
 */
function makeHard(state: MemoryState): void {
  if (state.stability) state.stability.value = 5.0;
  if (state.difficulty) state.difficulty.value = 7.5;
}

/** Returns true when this card was one of the due word cards. */
function patchCard(
  card: SeedCard,
  isDue: boolean,
  dueDate: string,
  pushedDate: string,
  stamp: string,
): boolean {
  const state = card.memory_history?.current_state;
  if (!state) return false;
  state.next_review_date = isDue ? dueDate : pushedDate;
  if (isDue) makeHard(state);
  if (card.memory_history) card.memory_history.last_review_date = stamp;
  return isDue;
}

/**
 * The onboarded corpus with due hard vocabulary cards.
 *
 * The `due-corpus` preset keeps kanji due, whose review views include
 * the writing practice — a card the capture walk stops on, so the
 * yesno/normal pair depends on a reroll lottery. A bounded slice of
 * word cards goes due in a high-difficulty state instead: every review
 * view of the hand is walkable (a fifth of them yesno), and the first
 * walk of the hand already proves both target kinds.
 */
export async function dueHardWords(context: PresetContext): Promise<void> {
  await onboarded(context);

  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Cards };
  };
  const cards = user.knowledge_set?.study_cards ?? {};
  const now = Date.now();
  const stamp = iso(now);
  const due = new Set<string>();
  for (const [id, card] of Object.entries(cards)) {
    if (due.size >= DUE_LIMIT) break;
    if (isVocabulary(card)) due.add(id);
  }
  const dueDate = iso(now - day);
  const pushedDate = iso(now + 30 * day);

  let patched = 0;
  for (const [id, card] of Object.entries(cards)) {
    if (patchCard(card, due.has(id), dueDate, pushedDate, stamp)) patched += 1;
  }
  if (patched === 0) {
    throw new Error(
      "due-hard-words: no Vocabulary card with memory state to patch",
    );
  }
  console.log(`[shots] due-hard-words: ${patched} vocabulary cards set due`);
  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
}
