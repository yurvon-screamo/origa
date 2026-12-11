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

/**
 * Worst overlap (px) of a ruby annotation with the glyph line above its own
 * line; 0 when no annotation crosses the line above.
 *
 * Generalized from the uwuwu#2257 table-cell oracle (PR 1115): pass
 * `{ byCell: true }` to measure per table cell, `{ byCell: false }` for the
 * root element as one group, or omit the option to auto-detect (cells when
 * the root contains any, the root itself otherwise). The 1115 call site
 * passes no option and keeps its cell behavior.
 */
export interface RubyOverlapOptions {
  byCell?: boolean;
}

export async function measureRubyOverlap(
  root: Locator,
  options?: RubyOverlapOptions,
): Promise<number> {
  return root.evaluate((node, byCell) => {
    const cells = [...node.querySelectorAll("td, th")];
    const groups: Element[] =
      byCell === true || (byCell === undefined && cells.length > 0)
        ? cells
        : [node];
    const range = document.createRange();
    interface GlyphRect {
      top: number;
      bottom: number;
    }
    // Local helper (evaluate callbacks are serialized — no module scope).
    const glyphsOf = (group: Element): GlyphRect[] => {
      const glyphs: GlyphRect[] = [];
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
          glyphs.push({ top: rect.top, bottom: rect.bottom });
        }
      }
      return glyphs;
    };
    let worst = 0;
    for (const group of groups) {
      const glyphs = glyphsOf(group);
      const lines = new Map<number, GlyphRect>();
      for (const glyph of glyphs) {
        const key = Math.round(glyph.top);
        const line = lines.get(key);
        if (!line) {
          lines.set(key, { ...glyph });
        } else {
          line.bottom = Math.max(line.bottom, glyph.bottom);
        }
      }
      const ordered = [...lines.values()].sort((a, b) => a.top - b.top);
      for (const rt of group.querySelectorAll("rt")) {
        const box = rt.getBoundingClientRect();
        if (box.width === 0 || box.height === 0) continue;
        // The annotated line is the first line at or below the annotation.
        const own = ordered.findIndex((line) => line.top >= box.top);
        if (own <= 0) continue;
        const above = ordered[own - 1]!;
        worst = Math.max(worst, Math.ceil(above.bottom - box.top));
      }
    }
    return worst;
  }, options?.byCell);
}

/**
 * Smallest ink gap (px) between neighbouring `rt` annotations on one visual
 * line inside `root`, or null when no line holds two annotations. Ink rects
 * come from Range over the rt text nodes — the element bbox includes
 * padding, so it would always read 0 against a padding-based gap fix.
 *
 * "Same line" = ink boxes whose vertical intervals overlap: annotations of
 * different bucket sizes (uwuwu#2258) have different tops on the same line,
 * so grouping by rounded rt top would miss exactly the pairs the adaptive
 * size creates.
 */
export async function measureRubyGap(root: Locator): Promise<number | null> {
  return root.evaluate((node) => {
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
    const inks: InkBox[] = [];
    const rts: Element[] = [...node.querySelectorAll("rt")];
    if (node.tagName === "RT") rts.unshift(node);
    for (const rt of rts) {
      const ink = inkOf(rt);
      if (ink) inks.push(ink);
    }
    inks.sort((a, b) => a.left - b.left);
    let worst: number | null = null;
    for (let i = 1; i < inks.length; i++) {
      const prev = inks[i - 1]!;
      const next = inks[i]!;
      const verticalOverlap =
        Math.min(prev.bottom, next.bottom) - Math.max(prev.top, next.top);
      if (verticalOverlap <= 0) continue;
      const gap = next.left - prev.right;
      worst = worst === null ? gap : Math.min(worst, gap);
    }
    return worst;
  });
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
  return root.evaluate(
    (node, wanted) => {
      interface Seg {
        surface: string;
        reading: string;
        width: number;
        top: number;
        basePx: number;
      }
      const surfaceOf = (ruby: Element): string => {
        let out = "";
        const walker = document.createTreeWalker(
          ruby,
          NodeFilter.SHOW_TEXT,
          {
            acceptNode: (text) => {
              const tag = text.parentElement?.tagName ?? "";
              return /^(RT|RP)$/.test(tag)
                ? NodeFilter.FILTER_REJECT
                : NodeFilter.FILTER_ACCEPT;
            },
          },
        );
        while (walker.nextNode()) {
          out += walker.currentNode.textContent ?? "";
        }
        return out;
      };
      const rubies: Element[] = [...node.querySelectorAll("ruby")];
      if (node.tagName === "RUBY") rubies.unshift(node);
      const segs: Seg[] = rubies.map((ruby) => {
        const box = ruby.getBoundingClientRect();
        return {
          surface: surfaceOf(ruby),
          reading: [...ruby.querySelectorAll("rt")]
            .map((rt) => rt.textContent ?? "")
            .join(""),
          width: box.width,
          top: Math.round(box.top),
          basePx: Number.parseFloat(getComputedStyle(ruby).fontSize),
        };
      });
      const allowed = (kana: number, glyphs: number, basePx: number) => {
        const floorEm = Math.max(0.45, 9 / basePx);
        return Math.max(1.25, (kana * floorEm) / glyphs) + 0.05;
      };
      return wanted.map((word) => {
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
            widthPx += seg.width;
            readingKana += seg.reading.length;
            tops.add(seg.top);
            if (surface === word) {
              const basePx = segs[start]!.basePx;
              const pitchEm =
                tops.size === 1
                  ? widthPx / word.length / basePx
                  : null;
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
          allowedEm: allowed(best.readingKana, word.length, best.basePx),
        };
      });
    },
    [...words],
  );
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
