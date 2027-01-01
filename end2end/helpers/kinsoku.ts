import type { Locator } from "@playwright/test";
import { SMALL_KANA, collectLines, measureWordLines, measureCellLines, allowedPitchEm } from "./kinsoku-part-a.ts";
import { brokenKinsokuLines, collectCellGeometry } from "./kinsoku-part-b.ts";
import { collectRootGeometry, groupInkLines } from "./kinsoku-part-c.ts";
import { measureWordPitch, measureRubySegments } from "./kinsoku-part-d.ts";
import { minRubyInkGap, measureRubyGap } from "./kinsoku-part-e.ts";
import { chainLines, rubyOverlapPx, measureRubyOverlap } from "./kinsoku-part-f.ts";
import { measureChains, countSplitWords } from "./kinsoku-part-g.ts";
export { measureChains, countSplitWords };

export { chainLines, rubyOverlapPx, measureRubyOverlap };

export { minRubyInkGap, measureRubyGap };

export { measureWordPitch, measureRubySegments };

export { groupInkLines };

export { brokenKinsokuLines };

export { SMALL_KANA, measureWordLines, measureCellLines, allowedPitchEm };


/**
 * Visual line measurement for kinsoku assertions.
 *
 * A Range over a single glyph gives its real client rect; grouping the glyphs
 * by rounded `top` recovers the lines the browser actually drew, including
 * furigana (the `<rt>`/`<rp>` annotations are rejected so only the surface
 * text counts). Shared by the large-word and table-cell checks so the two
 * cannot drift apart when one of the call sites changes.
 */



export interface LineGlyph {
  /** First visible glyph of the line. */
  first: string;
  /** Glyph immediately before it in its text node (a space means a new token). */
  previous: string;
  top: number;
  left: number;
  right: number;
  /** Cell index for per-cell grouping; 0 for a whole element. */
  group: number;
}

export interface LineGeometry {
  container: { left: number; right: number };
  lines: LineGlyph[];
}



/** One entry per visual line of a whole element, in draw order. */


/** One entry per visual line of every table cell, cell by cell. */


/**
 * Small kana that starts a line inside a chain, not a token after a space.
 *
 * Edge: the first glyph collected for a cell or element has an empty
 * `previous`, so it is treated as a break there too. Corpus cells never
 * start with small kana; this is recorded so the caller knows the oracle
 * measures line breaks, not word boundaries.
 */


export interface ChainLineReport {
  chain: string;
  /** Visual lines the chain spans in its widest occurrence; 0 = not found. */
  lines: number;
}

/** One surface glyph of a table cell with its raw client rect. */
export interface CellGlyph {
  ch: string;
  top: number;
  bottom: number;
}

/** Geometry of one table cell: surface glyphs (RT/RP excluded) + rt boxes. */
export interface CellGeometry {
  glyphs: CellGlyph[];
  annotations: Array<{ top: number; bottom: number }>;
}

/**
 * Single DOM collector for the chain/overlap oracles (the walker lives
 * here only — evaluate callbacks are serialized, so it cannot be shared
 * with collectLines across calls). All grouping logic below is pure.
 */


/**
 * Lines spanned by each Japanese chain (a run without explicit separators)
 * per cell surface text. A chain split by ruby markup is still one surface
 * string because RT/RP text never reaches the collector. Pure.
 */


/**
 * Worst overlap (px, ceil) of a ruby annotation with the glyph line above
 * its own line, per table cell; 0 when no annotation crosses the line
 * above. Pure.
 */


export interface RubyOverlapOptions {
  byCell?: boolean;
}

/** One "cell" geometry collected from an arbitrary root (evaluate callback). */


/** Lines spanned by each chain in the table cells of `root` (see chainLines). */


/**
 * Worst ruby overlap (px) in `root` (see rubyOverlapPx).
 *
 * Generalized from the uwuwu#2257 table-cell oracle: `{ byCell: true }`
 * measures per table cell, `{ byCell: false }` measures the root element
 * as one group, omitting the option auto-detects (cells when the root
 * contains any, the root itself otherwise) — the 2257 call site passes no
 * option and keeps its cell behavior. Grouping math is the shared pure
 * `rubyOverlapPx`; only DOM collection differs per mode.
 */


/** Ink rectangle of one `rt` annotation, in page coordinates. */
export interface RubyInkBox {
  top: number;
  bottom: number;
  left: number;
  right: number;
}

/**
 * Cluster ink boxes into visual lines by vertical-interval overlap.
 * Annotations of different bucket sizes (uwuwu#2258) have different tops
 * on the same line, so grouping by rounded top misses exactly the pairs
 * the adaptive size creates; and sorting all boxes by left interleaves
 * lines (a next-line annotation can land between two same-line neighbours
 * and hide their pair — the round-1 review counterexample, pinned in
 * kinsoku.test.ts).
 */


/**
 * Smallest ink gap (px) between neighbouring annotations on one visual
 * line — adjacent pairs inside each ink line group, never across lines.
 * Null when no line holds two annotations.
 */


/**
 * Smallest ink gap (px) between neighbouring `rt` annotations on one visual
 * line inside `root`, or null when no line holds two annotations. Ink rects
 * come from Range over the rt text nodes — the element bbox includes
 * padding, so it would always read 0 against a padding-based gap fix.
 * Pairing itself is `minRubyInkGap` (pure, unit-tested); only ink
 * collection runs in the page.
 */


/**
 * Allowed average pitch (em) of a word's base glyphs under the uwuwu#2258
 * norm: the 1.25em ceiling, relaxed only by the 9px readability floor of
 * the annotation size when the base font is small. The +0.05em is the
 * measurement tolerance both the fix slices and the acceptance share.
 */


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


export interface RubySegmentReport {
  surface: string;
  reading: string;
  widthPx: number;
  basePx: number;
  /** Rounded top of the ruby box — segments on one line share it. */
  top: number;
}

/**
 * Every ruby segment inside `root` with its surface, reading and rendered
 * width (uwuwu#2258): the raw material for per-segment pitch assertions in
 * BDD steps, where the wanted words are whatever the seeded screen shows.
 */


/** Counts Russian words split across more than one visual line in cells. */

