import { readFileSync } from "node:fs";
import { join } from "node:path";

import { resolveCdnSource } from "../config.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import { byCodePoint, dueWords, selectDueSlice, wordOf } from "./due-words.ts";
import type { PresetContext } from "./index.ts";

const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

/** How many phrases the lesson may draw — the tail cap of the lesson builder. */
const KEPT_PHRASES = 5;
/** One hour between two kept phrases: the lesson orders cards by date. */
const KEPT_DATE_STEP_MS = 60 * 60 * 1000;
const KEPT_DUE_BASE = "2020-01-01T00:00:00Z";
const FAR_FUTURE = "2099-01-01T00:00:00Z";

interface SeedCard {
  card_id?: string;
  card?: Record<string, unknown>;
  memory_history?: {
    current_state?: Record<string, unknown> | null;
    last_review_date?: string | null;
    reps?: number;
  } | null;
}

/** One entry of the corpus phrase index (`phrases/phrase_index.json`). */
interface PhraseIndexEntry {
  /** The phrase id — an id of the corpus, the same on every profile. */
  i: string;
  /** The tokens of the phrase; a vocabulary word among them anchors it. */
  t: string[];
}

const phraseIdOf = (card: SeedCard): string =>
  (card.card?.Phrase as { phrase_id?: string } | undefined)?.phrase_id ?? "";

/**
 * The phrase ids of the corpus that anchor on one of `words`, by phrase
 * id. Read from the local corpus: the same index the bundle loads.
 */
export function anchoredPhraseIds(words: ReadonlySet<string>): string[] {
  const { cacheDir } = resolveCdnSource();
  if (cacheDir === null) {
    throw new Error(
      "phrase-listen needs the local corpus (ORIGA_CDN_DIR) for the phrase index",
    );
  }
  const index = JSON.parse(
    readFileSync(join(cacheDir, "phrases", "phrase_index.json"), "utf8"),
  ) as { phrases: PhraseIndexEntry[] };
  return index.phrases
    .filter((entry) => entry.t.some((token) => words.has(token)))
    .map((entry) => entry.i)
    .sort(byCodePoint);
}

/**
 * A due-vocabulary core plus a fixed, small set of due phrase cards.
 *
 * The kept phrases anchor on words of the due slice, so the lesson takes
 * them as anchored review phrases — after the first showing of their
 * anchor word, on every profile alike: the slice is picked by word text
 * and the phrase ids belong to the corpus. Every other phrase, the new
 * ones included, waits until 2099: left as new cards they would enter by
 * their card ids, and those differ per profile. A review phrase needs
 * another phrase of the lesson with a different answer for the listen
 * view — the kept set provides it.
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

  const sliceWords = new Set(selectDueSlice(cards, 24).map(([, card]) => wordOf(card)));
  const kept = anchoredPhraseIds(sliceWords)
    .filter((phraseId) =>
      Object.values(cards).some((card) => phraseIdOf(card) === phraseId),
    )
    .slice(0, KEPT_PHRASES);
  const keptDateAt = (phraseId: string): string =>
    iso(Date.parse(KEPT_DUE_BASE) - kept.indexOf(phraseId) * KEPT_DATE_STEP_MS);

  for (const card of Object.values(cards)) {
    const phraseId = phraseIdOf(card);
    if (phraseId === "") continue;
    const history = (card.memory_history ??= {});
    history.current_state ??= {};
    history.current_state.next_review_date = kept.includes(phraseId)
      ? keptDateAt(phraseId)
      : FAR_FUTURE;
    history.current_state.card_state = "Review";
    history.reps ??= 2;
    history.last_review_date ??= stamp;
  }
  console.log(
    `[shots] phrase-listen: ${kept.length} anchored phrases kept due`,
  );

  await writeStoredUser(context.page, stored.key, JSON.stringify(user));
  await context.page.reload({ waitUntil: "domcontentloaded" });
  await context.page.waitForURL(/\/home$/, { timeout: 120_000 });
}
