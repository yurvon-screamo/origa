// Part of `kinsoku.ts`, extracted without behavior change (uwuwu#3493).
import type { Locator } from "@playwright/test";
import { collectRootGeometry, groupInkLines } from "./kinsoku-part-c.ts";
import type { RubyInkBox } from "./kinsoku";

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
