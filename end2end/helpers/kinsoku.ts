import type { Locator } from "@playwright/test";

/**
 * Visual line measurement for kinsoku assertions.
 *
 * A Range over a single glyph gives its real client rect; grouping the glyphs
 * by rounded `top` recovers the lines the browser actually drew, including
 * furigana (the `<rt>`/`<rp>` annotations are rejected so only the surface
 * text counts). Shared by the large-word and table-cell checks so the two
 * cannot drift apart when one of the call sites changes.
 */

export const SMALL_KANA =
  /^[ぁぃぅぇぉっゃゅょゎゐゑーァィゥェォッャュョヮー]$/u;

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

async function collectLines(
  root: Locator,
  byCell: boolean,
): Promise<LineGeometry> {
  return root.evaluate((node, byCell) => {
    const groups: Element[] = byCell
      ? [...node.querySelectorAll("td, th")]
      : [node];
    const box = node.getBoundingClientRect();
    const range = document.createRange();
    const glyphs: Array<{
      ch: string;
      previous: string;
      top: number;
      left: number;
      right: number;
      group: number;
    }> = [];

    groups.forEach((group, groupIndex) => {
      const walker = document.createTreeWalker(group, NodeFilter.SHOW_TEXT, {
        acceptNode: (text) => {
          const tag = text.parentElement?.tagName ?? "";
          return /^(RT|RP)$/.test(tag)
            ? NodeFilter.FILTER_REJECT
            : NodeFilter.FILTER_ACCEPT;
        },
      });
      while (walker.nextNode()) {
        const textNode = walker.currentNode;
        const text = textNode.textContent ?? "";
        for (let i = 0; i < text.length; i++) {
          range.setStart(textNode, i);
          range.setEnd(textNode, i + 1);
          const rect = range.getClientRects()[0];
          if (!rect || rect.width === 0 || rect.height === 0) continue;
          glyphs.push({
            ch: text[i] ?? "",
            previous: i > 0 ? (text[i - 1] ?? "") : "",
            top: Math.round(rect.top),
            left: rect.left,
            right: rect.right,
            group: byCell ? groupIndex : 0,
          });
        }
      }
    });

    const byLine = new Map<string, (typeof glyphs)[number][]>();
    for (const glyph of glyphs) {
      const key = `${glyph.group}:${glyph.top}`;
      const line = byLine.get(key) ?? [];
      line.push(glyph);
      byLine.set(key, line);
    }
    return {
      container: { left: box.left, right: box.right },
      lines: [...byLine.entries()]
        .sort(([a], [b]) => {
          const [groupA, topA] = a.split(":").map(Number);
          const [groupB, topB] = b.split(":").map(Number);
          return groupA - groupB || topA - topB;
        })
        .map(([, line]) => {
          const sorted = line.sort((a, b) => a.left - b.left);
          const first = sorted[0]!;
          return {
            first: first.ch,
            previous: first.previous,
            top: first.top,
            left: Math.min(...sorted.map((g) => g.left)),
            right: Math.max(...sorted.map((g) => g.right)),
            group: first.group,
          };
        }),
    };
  }, byCell);
}

/** One entry per visual line of a whole element, in draw order. */
export async function measureWordLines(root: Locator): Promise<LineGeometry> {
  return collectLines(root, false);
}

/** One entry per visual line of every table cell, cell by cell. */
export async function measureCellLines(root: Locator): Promise<LineGeometry> {
  return collectLines(root, true);
}

/**
 * Small kana that starts a line inside a chain, not a token after a space.
 *
 * Edge: the first glyph collected for a cell or element has an empty
 * `previous`, so it is treated as a break there too. Corpus cells never
 * start with small kana; this is recorded so the caller knows the oracle
 * measures line breaks, not word boundaries.
 */
export function brokenKinsokuLines(lines: LineGlyph[]): string[] {
  return lines
    .filter((line) => SMALL_KANA.test(line.first) && !/\s/.test(line.previous))
    .map((line) => line.first);
}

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
async function collectCellGeometry(root: Locator): Promise<CellGeometry[]> {
  return root.evaluate((node) => {
    const range = document.createRange();
    const cells: CellGeometry[] = [];
    for (const cell of node.querySelectorAll("td, th")) {
      const glyphs: CellGlyph[] = [];
      const walker = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT, {
        acceptNode: (text) => {
          const tag = text.parentElement?.tagName ?? "";
          return /^(RT|RP)$/.test(tag)
            ? NodeFilter.FILTER_REJECT
            : NodeFilter.FILTER_ACCEPT;
        },
      });
      while (walker.nextNode()) {
        const textNode = walker.currentNode;
        const text = textNode.textContent ?? "";
        for (let i = 0; i < text.length; i++) {
          range.setStart(textNode, i);
          range.setEnd(textNode, i + 1);
          const rect = range.getClientRects()[0];
          if (!rect || rect.width === 0 || rect.height === 0) continue;
          glyphs.push({
            ch: text[i] ?? "",
            top: rect.top,
            bottom: rect.bottom,
          });
        }
      }
      const annotations = [...cell.querySelectorAll("rt")]
        .map((rt) => rt.getBoundingClientRect())
        .filter((box) => box.width > 0 && box.height > 0)
        .map((box) => ({ top: box.top, bottom: box.bottom }));
      cells.push({ glyphs, annotations });
    }
    return cells;
  });
}

/**
 * Lines spanned by each Japanese chain (a run without explicit separators)
 * per cell surface text. A chain split by ruby markup is still one surface
 * string because RT/RP text never reaches the collector. Pure.
 */
export function chainLines(
  cells: CellGeometry[],
  chains: string[],
): ChainLineReport[] {
  const report = chains.map((chain) => ({ chain, lines: 0 }));
  for (const cell of cells) {
    const surface = cell.glyphs.map((glyph) => glyph.ch).join("");
    for (const entry of report) {
      let from = 0;
      for (;;) {
        const at = surface.indexOf(entry.chain, from);
        if (at < 0) break;
        const tops = new Set(
          cell.glyphs
            .slice(at, at + entry.chain.length)
            .map((glyph) => Math.round(glyph.top)),
        );
        entry.lines = Math.max(entry.lines, tops.size);
        from = at + entry.chain.length;
      }
    }
  }
  return report;
}

/**
 * Worst overlap (px, ceil) of a ruby annotation with the glyph line above
 * its own line, per table cell; 0 when no annotation crosses the line
 * above. Pure.
 */
export function rubyOverlapPx(cells: CellGeometry[]): number {
  let worst = 0;
  for (const cell of cells) {
    const lines = new Map<number, { top: number; bottom: number }>();
    for (const glyph of cell.glyphs) {
      const key = Math.round(glyph.top);
      const line = lines.get(key);
      if (!line) {
        lines.set(key, { top: glyph.top, bottom: glyph.bottom });
      } else {
        line.bottom = Math.max(line.bottom, glyph.bottom);
      }
    }
    const ordered = [...lines.values()].sort((a, b) => a.top - b.top);
    for (const box of cell.annotations) {
      // The annotated line is the first line at or below the annotation.
      const own = ordered.findIndex((line) => line.top >= box.top);
      if (own <= 0) continue;
      const above = ordered[own - 1]!;
      worst = Math.max(worst, Math.ceil(above.bottom - box.top));
    }
  }
  return worst;
}

export interface RubyOverlapOptions {
  byCell?: boolean;
}

/** One "cell" geometry collected from an arbitrary root (evaluate callback). */
async function collectRootGeometry(root: Locator): Promise<CellGeometry[]> {
  return root.evaluate((node) => {
    const range = document.createRange();
    const glyphs: CellGlyph[] = [];
    const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT, {
      acceptNode: (text) => {
        const tag = text.parentElement?.tagName ?? "";
        return /^(RT|RP)$/.test(tag)
          ? NodeFilter.FILTER_REJECT
          : NodeFilter.FILTER_ACCEPT;
      },
    });
    while (walker.nextNode()) {
      const textNode = walker.currentNode;
      const text = textNode.textContent ?? "";
      for (let i = 0; i < text.length; i++) {
        range.setStart(textNode, i);
        range.setEnd(textNode, i + 1);
        const rect = range.getClientRects()[0];
        if (!rect || rect.width === 0 || rect.height === 0) continue;
        glyphs.push({
          ch: text[i] ?? "",
          top: rect.top,
          bottom: rect.bottom,
        });
      }
    }
    const annotations = [...node.querySelectorAll("rt")]
      .map((rt) => rt.getBoundingClientRect())
      .filter((box) => box.width > 0 && box.height > 0)
      .map((box) => ({ top: box.top, bottom: box.bottom }));
    return [{ glyphs, annotations }];
  });
}

/** Lines spanned by each chain in the table cells of `root` (see chainLines). */
export async function measureChains(
  root: Locator,
  chains: string[],
): Promise<ChainLineReport[]> {
  return chainLines(await collectCellGeometry(root), chains);
}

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
export async function measureRubyOverlap(
  root: Locator,
  options?: RubyOverlapOptions,
): Promise<number> {
  const cells = await collectCellGeometry(root);
  if (
    options?.byCell === false ||
    (options?.byCell === undefined && cells.length === 0)
  ) {
    return rubyOverlapPx(await collectRootGeometry(root));
  }
  return rubyOverlapPx(cells);
}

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
export function groupInkLines(inks: RubyInkBox[]): RubyInkBox[][] {
  const groups: Array<{ top: number; bottom: number; boxes: RubyInkBox[] }> =
    [];
  const byTop = [...inks].sort((a, b) => a.top - b.top);
  for (const ink of byTop) {
    const group = groups.find((g) => ink.top < g.bottom && g.top < ink.bottom);
    if (group) {
      group.top = Math.min(group.top, ink.top);
      group.bottom = Math.max(group.bottom, ink.bottom);
      group.boxes.push(ink);
    } else {
      groups.push({ top: ink.top, bottom: ink.bottom, boxes: [ink] });
    }
  }
  return groups.map((g) => g.boxes);
}

/**
 * Smallest ink gap (px) between neighbouring annotations on one visual
 * line — adjacent pairs inside each ink line group, never across lines.
 * Null when no line holds two annotations.
 */
export function minRubyInkGap(inks: RubyInkBox[]): number | null {
  let worst: number | null = null;
  for (const line of groupInkLines(inks)) {
    line.sort((a, b) => a.left - b.left);
    for (let i = 1; i < line.length; i++) {
      const gap = line[i]!.left - line[i - 1]!.right;
      worst = worst === null ? gap : Math.min(worst, gap);
    }
  }
  return worst;
}

/**
 * Smallest ink gap (px) between neighbouring `rt` annotations on one visual
 * line inside `root`, or null when no line holds two annotations. Ink rects
 * come from Range over the rt text nodes — the element bbox includes
 * padding, so it would always read 0 against a padding-based gap fix.
 * Pairing itself is `minRubyInkGap` (pure, unit-tested); only ink
 * collection runs in the page.
 */
export async function measureRubyGap(root: Locator): Promise<number | null> {
  const inks = await root.evaluate((node) => {
    const range = document.createRange();
    interface InkBox {
      top: number;
      bottom: number;
      left: number;
      right: number;
    }
    const inkOf = (rt: Element): InkBox | null => {
      let top = Infinity;
      let bottom = -Infinity;
      let left = Infinity;
      let right = -Infinity;
      const walker = document.createTreeWalker(rt, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const textNode = walker.currentNode;
        range.setStart(textNode, 0);
        range.setEnd(textNode, textNode.textContent?.length ?? 0);
        for (const rect of range.getClientRects()) {
          top = Math.min(top, rect.top);
          bottom = Math.max(bottom, rect.bottom);
          left = Math.min(left, rect.left);
          right = Math.max(right, rect.right);
        }
      }
      if (!Number.isFinite(left)) return null;
      return { top, bottom, left, right };
    };
    const boxes: InkBox[] = [];
    const rts: Element[] = [...node.querySelectorAll("rt")];
    if (node.tagName === "RT") rts.unshift(node);
    for (const rt of rts) {
      const ink = inkOf(rt);
      if (ink) boxes.push(ink);
    }
    return boxes;
  });
  return minRubyInkGap(inks);
}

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
export async function measureRubySegments(
  root: Locator,
): Promise<RubySegmentReport[]> {
  return root.evaluate((node) => {
    const surfaceOf = (ruby: Element): string => {
      let out = "";
      const walker = document.createTreeWalker(ruby, NodeFilter.SHOW_TEXT, {
        acceptNode: (text) => {
          const tag = text.parentElement?.tagName ?? "";
          return /^(RT|RP)$/.test(tag)
            ? NodeFilter.FILTER_REJECT
            : NodeFilter.FILTER_ACCEPT;
        },
      });
      while (walker.nextNode()) {
        out += walker.currentNode.textContent ?? "";
      }
      return out;
    };
    const rubies: Element[] = [...node.querySelectorAll("ruby")];
    if (node.tagName === "RUBY") rubies.unshift(node);
    return rubies.map((ruby) => {
      const box = ruby.getBoundingClientRect();
      return {
        surface: surfaceOf(ruby),
        reading: [...ruby.querySelectorAll("rt")]
          .map((rt) => rt.textContent ?? "")
          .join(""),
        widthPx: box.width,
        basePx: Number.parseFloat(getComputedStyle(ruby).fontSize),
        top: Math.round(box.top),
      };
    });
  });
}

/** Counts Russian words split across more than one visual line in cells. */
export async function countSplitWords(root: Locator): Promise<number> {
  return root.evaluate((node) => {
    const range = document.createRange();
    let split = 0;
    for (const cell of node.querySelectorAll("td, th")) {
      const walker = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const textNode = walker.currentNode;
        const text = textNode.textContent ?? "";
        for (const match of text.matchAll(/[А-Яа-яЁё]{3,}/g)) {
          const start = match.index ?? 0;
          range.setStart(textNode, start);
          range.setEnd(textNode, start + match[0].length);
          const tops = new Set(
            [...range.getClientRects()].map((rect) => Math.round(rect.top)),
          );
          if (tops.size > 1) split++;
        }
      }
    }
    return split;
  });
}
