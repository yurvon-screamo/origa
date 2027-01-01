/**
 * The answer text of a quiz option tile, for the capture walks that must
 * pick a wrong option without knowing the card.
 *
 * A tile renders its label and the keyboard digit that selects it, as two
 * text nodes: `"птица\n1"`. A walk that compares the whole tile text with
 * the right answer never matches, takes the first tile for a wrong one and
 * clicks the right answer whenever it is dealt first (uwuwu #3481: the
 * kanji triad capture lost its answer frames on such a deal).
 */

/** The label of a quiz option tile: its text without the keyboard digit. */
export function quizOptionLabel(tileText: string): string {
  return tileText
    .trim()
    .replace(/\s+\d+\s*$/, "")
    .trim();
}
