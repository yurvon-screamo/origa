import { readStoredUser, writeStoredUser } from "../seed.ts";
import { onboarded } from "./onboarded.ts";
import type { PresetContext } from "./index.ts";

const day = 24 * 60 * 60 * 1000;
const DUE_LIMIT = 24;

const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

export type MemoryState = {
  next_review_date?: string;
  stability?: { value?: number };
  difficulty?: { value?: number };
};

export interface SeedCard {
  card?: { Vocabulary?: { word?: { text?: string } } } & Record<
    string,
    unknown
  >;
  memory_history?: {
    current_state?: MemoryState | null;
    last_review_date?: string | null;
  } | null;
}

export type Cards = Record<string, SeedCard>;

/** One memory rewrite applied to every due card of the slice. */
export type MemoryPatch = (state: MemoryState) => void;

/**
 * The distance between the review dates of two due cards: the lesson
 * orders cards by date, so distinct dates give every profile the same
 * hand order whatever the ids of its cards.
 */
export const DUE_DATE_STEP_MS = 60 * 60 * 1000;

function isVocabulary(card: SeedCard | undefined): boolean {
  return Object.keys(card?.card ?? {})[0] === "Vocabulary";
}

/** Known, low-difficulty memory makes AudioRecall the live audio view. */
export function makeKnown(state: MemoryState): void {
  if (state.stability) state.stability.value = 30.0;
  if (state.difficulty) state.difficulty.value = 4.0;
}

/**
 * High-difficulty memory (difficulty above the threshold with stability
 * below the cap, `is_high_difficulty`): the review generator deals the
 * walkable formats — Normal / Quiz / YesNo / AudioRecall / Reversed —
 * and never the writing practice (a kanji-review-only view the capture
 * walk cannot advance past, uwuwu#1768).
 */
export function makeHard(state: MemoryState): void {
  if (state.stability) state.stability.value = 5.0;
  if (state.difficulty) state.difficulty.value = 7.5;
}

/** The shared inputs of one patch run: dates, stamp and memory rewrite. */
interface PatchRun {
  /** The review date of the due card at its position in the slice. */
  dueDateAt: (position: number) => string;
  pushedDate: string;
  stamp: string;
  patch: MemoryPatch;
}

/** Returns true when this card was one of the due word cards. */
function patchCard(
  card: SeedCard,
  isDueAt: number | undefined,
  run: PatchRun,
): boolean {
  const state = card.memory_history?.current_state;
  if (!state) return false;
  state.next_review_date =
    isDueAt === undefined ? run.pushedDate : run.dueDateAt(isDueAt);
  if (isDueAt !== undefined) run.patch(state);
  if (card.memory_history) card.memory_history.last_review_date = run.stamp;
  return isDueAt !== undefined;
}

/**
 * Orders strings by code points — the same order on every machine. The
 * default `localeCompare` depends on the locale of the process, and a
 * seed is worthless if the slice it orders is picked differently elsewhere.
 */
export function byCodePoint(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

/** The word of a vocabulary card in the wire shape, "" when there is none. */
export function wordOf(card: SeedCard): string {
  return card.card?.Vocabulary?.word?.text ?? "";
}

/**
 * The due slice: the vocabulary cards that have a word, by word text —
 * the same cards on every profile, whatever the order of the stored map.
 */
export function selectDueSlice(
  cards: Cards,
  limit: number,
): [string, SeedCard][] {
  return Object.entries(cards)
    .filter(([, card]) => isVocabulary(card) && wordOf(card) !== "")
    .sort(
      ([idA, a], [idB, b]) =>
        byCodePoint(wordOf(a), wordOf(b)) || byCodePoint(idA, idB),
    )
    .slice(0, limit);
}

/**
 * The onboarded corpus with a bounded slice of due vocabulary cards.
 *
 * `due-corpus` keeps only kanji due; the slice here carries the memory
 * the caller wants — `makeKnown` for AudioRecall, `makeHard` for the
 * recognition mix. `last_review_date` is bumped so the local seed wins
 * the LWW merge against the server snapshot.
 */
export async function seedDueVocabulary(
  context: PresetContext,
  patch: MemoryPatch,
  name: string,
  limit = DUE_LIMIT,
): Promise<void> {
  await onboarded(context);

  const stored = await readStoredUser(context.page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Cards };
  };
  const cards = user.knowledge_set?.study_cards ?? {};
  const now = Date.now();
  const stamp = iso(now);
  const dueAt = new Map<string, number>();
  selectDueSlice(cards, limit).forEach(([id], position) =>
    dueAt.set(id, position),
  );
  let patched = 0;
  const run = {
    dueDateAt: (position: number) =>
      iso(now - day - position * DUE_DATE_STEP_MS),
    pushedDate: iso(now + 30 * day),
    stamp,
    patch,
  };
  for (const [id, card] of Object.entries(cards)) {
    if (patchCard(card, dueAt.get(id), run)) patched += 1;
  }
  if (patched === 0) {
    throw new Error(`${name}: no Vocabulary card with memory state to patch`);
  }
  console.log(`[shots] ${name}: ${patched} vocabulary cards set due`);
  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
}

/**
 * The onboarded corpus with due vocabulary cards.
 *
 * AudioRecall is drawn from review Vocabulary cards.
 */
export async function dueWords(context: PresetContext): Promise<void> {
  await seedDueVocabulary(context, makeKnown, "due-words");
}
