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
