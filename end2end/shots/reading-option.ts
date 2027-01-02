/**
 * Picking a wrong option in the word-reading quiz of the kanji triad.
 *
 * Every option of that quiz is a reading of the quizzed kanji, so the kanji
 * dictionary cannot tell the right one. The furigana dictionary can: it
 * lists every reading a word is read with. An option that is none of the
 * word's readings is a wrong option by construction.
 */

import { quizOptionLabel } from "./quiz-option-label.ts";

/**
 * Index of a wrong reading option: the first tile whose label is not a
 * reading of the word. `null` when every tile is one, or there is no tile.
 */
export function wrongReadingIndex(
  tiles: ReadonlyArray<string>,
  wordReadings: ReadonlyArray<string>,
): number | null {
  const index = tiles.findIndex(
    (tile) => !wordReadings.includes(quizOptionLabel(tile)),
  );
  return index >= 0 ? index : null;
}

/** The readings a word is read with, from the furigana dictionary text. */
export function wordReadings(
  furiganaDictionary: string,
  word: string,
): string[] {
  const prefix = `${word}|`;
  const readings: string[] = [];
  // The file opens with a byte order mark; it belongs to no word.
  for (const line of furiganaDictionary.replace(/^\uFEFF/, "").split("\n")) {
    if (!line.startsWith(prefix)) continue;
    const reading = line.slice(prefix.length).split("|")[0];
    if (reading && !readings.includes(reading)) readings.push(reading);
  }
  return readings;
}
