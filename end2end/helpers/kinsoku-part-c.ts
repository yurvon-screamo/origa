// Part of `kinsoku.ts`, extracted without behavior change (uwuwu#3493).
import type { Locator } from "@playwright/test";
import type { CellGlyph, CellGeometry, RubyInkBox } from "./kinsoku";

export async function collectRootGeometry(
  root: Locator,
): Promise<CellGeometry[]> {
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
