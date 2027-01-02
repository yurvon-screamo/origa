/**
 * Ruby ink measurement: annotation ink boxes grouped into lines, the
 * minimum ink gap between neighbouring ruby, and per-segment ruby
 * coverage of a word. DOM collection stays inside each measure call.
 */

import type { Locator } from "@playwright/test";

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
