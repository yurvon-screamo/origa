/**
 * Word pitch rules: how far a gloss may sit from its word (em), and
 * the measured pitch report for a presented word.
 */

import type { Locator } from "@playwright/test";

import { measureRubySegments } from "./kinsoku_segments.ts";

/**
 * Allowed average pitch (em) of a word's base glyphs under the uwuwu#2258
 * norm: the 1.25em ceiling, relaxed only by the 9px readability floor of
 * the annotation size when the base font is small. The +0.05em is the
 * measurement tolerance both the fix slices and the acceptance share.

 */
export function allowedPitchEm(
  readingKana: number,
  baseGlyphs: number,
  basePx: number,
): number {
  const floorEm = Math.max(0.45, 9 / basePx);
  return Math.max(1.25, (readingKana * floorEm) / baseGlyphs) + 0.05;
}

export interface WordPitchReport {
  word: string;
  found: boolean;
  /** Visual lines the occurrence spans; the norm applies only on one line. */
  lines: number;
  /** Ruby segments the word is built from (1 = grouped, N = per-kanji chain). */
  segments: number;
  readingKana: number;
  baseGlyphs: number;
  basePx: number;
  widthPx: number;
  /** Average pitch: segment width / base glyphs / base font size, in em. */
  pitchEm: number | null;
  allowedEm: number;
}

/**
 * Average pitch of each wanted word's base glyphs (uwuwu#2258 norm). A word
 * is matched as one ruby segment or as a chain of neighbouring segments
 * whose surfaces concatenate to it; the worst (largest) pitch occurrence
 * is reported. Words split across lines are reported with `lines > 1` and
 * a null pitch — the norm does not apply to them, they are diagnostics.
 */
export async function measureWordPitch(
  root: Locator,
  words: string[],
): Promise<WordPitchReport[]> {
  // Segment collection lives in measureRubySegments (one serialized DOM
  // walk); the chain matching and the norm are pure TS over its report.
  const segs = await measureRubySegments(root);
  return words.map((word) => {
    let best: {
      lines: number;
      segments: number;
      readingKana: number;
      widthPx: number;
      pitchEm: number | null;
      basePx: number;
    } | null = null;
    for (let start = 0; start < segs.length; start++) {
      let surface = "";
      let widthPx = 0;
      let readingKana = 0;
      const tops = new Set<number>();
      for (let end = start; end < segs.length; end++) {
        const seg = segs[end]!;
        surface += seg.surface;
        widthPx += seg.widthPx;
        readingKana += seg.reading.length;
        tops.add(seg.top);
        if (surface === word) {
          const basePx = segs[start]!.basePx;
          const pitchEm =
            tops.size === 1 ? widthPx / word.length / basePx : null;
          if (
            !best ||
            (pitchEm !== null &&
              (best.pitchEm === null || pitchEm > best.pitchEm))
          ) {
            best = {
              lines: tops.size,
              segments: end - start + 1,
              readingKana,
              widthPx,
              pitchEm,
              basePx,
            };
          }
          break;
        }
        if (!word.startsWith(surface)) break;
      }
    }
    if (!best) {
      return {
        word,
        found: false,
        lines: 0,
        segments: 0,
        readingKana: 0,
        baseGlyphs: word.length,
        basePx: 0,
        widthPx: 0,
        pitchEm: null,
        allowedEm: 0,
      };
    }
    return {
      word,
      found: true,
      lines: best.lines,
      segments: best.segments,
      readingKana: best.readingKana,
      baseGlyphs: word.length,
      basePx: best.basePx,
      widthPx: best.widthPx,
      pitchEm: best.pitchEm,
      allowedEm: allowedPitchEm(best.readingKana, word.length, best.basePx),
    };
  });
}
