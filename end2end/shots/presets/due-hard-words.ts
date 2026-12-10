import type { PresetContext } from "./index.ts";
import { makeHard, seedDueVocabulary } from "./due-words.ts";

/**
 * The onboarded corpus with due hard vocabulary cards.
 *
 * The `due-corpus` kanji seed truncates the review-body walk on the
 * unskippable writing card. A bounded slice of word cards goes due in
 * a high-difficulty state instead: every review view of the hand is
 * walkable (Normal / Quiz / YesNo / AudioRecall / Reversed, plus the
 * example companions), so the target kinds are caught without a
 * reroll lottery.
 */
export async function dueHardWords(context: PresetContext): Promise<void> {
  await seedDueVocabulary(context, makeHard, "due-hard-words");
}
