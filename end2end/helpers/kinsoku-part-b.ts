// Part of `kinsoku.ts`, extracted without behavior change (uwuwu#3493).
import type { Locator } from "@playwright/test";
import {
  SMALL_KANA,
  collectLines,
  measureWordLines,
  measureCellLines,
  allowedPitchEm,
} from "./kinsoku-part-a.ts";
import type { LineGlyph, CellGlyph, CellGeometry } from "./kinsoku";

export function brokenKinsokuLines(lines: LineGlyph[]): string[] {
  return lines
    .filter((line) => SMALL_KANA.test(line.first) && !/\s/.test(line.previous))
    .map((line) => line.first);
}

export async function collectCellGeometry(
  root: Locator,
): Promise<CellGeometry[]> {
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
