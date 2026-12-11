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

/**
 * Lines spanned by each Japanese chain (a run without explicit separators)
 * inside the table cells of `root`. Surface glyphs exclude RT/RP, so a
 * chain split by ruby markup is still measured as one surface string.
 * Every cell is searched; the report keeps the worst occurrence.
 */
export async function measureChains(
  root: Locator,
  chains: string[],
): Promise<ChainLineReport[]> {
  return root.evaluate(
    (node, wanted) => {
      const range = document.createRange();
      // Local helper (evaluate callbacks are serialized — no module scope).
      const glyphsOf = (cell: Element) => {
        const glyphs: Array<{ ch: string; top: number }> = [];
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
            glyphs.push({ ch: text[i] ?? "", top: Math.round(rect.top) });
          }
        }
        return glyphs;
      };
      const report = wanted.map((chain) => ({ chain, lines: 0 }));
      for (const cell of node.querySelectorAll("td, th")) {
        const glyphs = glyphsOf(cell);
        const surface = glyphs.map((glyph) => glyph.ch).join("");
        for (const entry of report) {
          let from = 0;
          for (;;) {
            const at = surface.indexOf(entry.chain, from);
            if (at < 0) break;
            const tops = new Set(
              glyphs
                .slice(at, at + entry.chain.length)
                .map((glyph) => glyph.top),
            );
            entry.lines = Math.max(entry.lines, tops.size);
            from = at + entry.chain.length;
          }
        }
      }
      return report;
    },
    [...chains],
  );
}

/**
 * Worst overlap (px) of a ruby annotation with the glyph line above its own
 * line, per table cell; 0 when no annotation crosses the line above.
 */
export async function measureRubyOverlap(root: Locator): Promise<number> {
  return root.evaluate((node) => {
    const range = document.createRange();
    interface GlyphRect {
      top: number;
      bottom: number;
    }
    // Local helper (evaluate callbacks are serialized — no module scope).
    const glyphsOf = (cell: Element): GlyphRect[] => {
      const glyphs: GlyphRect[] = [];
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
          glyphs.push({ top: rect.top, bottom: rect.bottom });
        }
      }
      return glyphs;
    };
    let worst = 0;
    for (const cell of node.querySelectorAll("td, th")) {
      const glyphs = glyphsOf(cell);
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
      for (const rt of cell.querySelectorAll("rt")) {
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
