// Part of `kinsoku.ts`, extracted without behavior change (uwuwu#3493).
import type { Locator } from "@playwright/test";
import { brokenKinsokuLines, collectCellGeometry } from "./kinsoku-part-b.ts";
import {
  chainLines,
  rubyOverlapPx,
  measureRubyOverlap,
} from "./kinsoku-part-f.ts";
import type { ChainLineReport } from "./kinsoku";

export async function measureChains(
  root: Locator,
  chains: string[],
): Promise<ChainLineReport[]> {
  return chainLines(await collectCellGeometry(root), chains);
}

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
