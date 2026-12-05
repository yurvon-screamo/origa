import type { Page } from "@playwright/test";

export interface InkMeasurement {
  tag: { x: number; y: number; width: number; height: number };
  textBox: { x: number; y: number; width: number; height: number };
  inkRects: { x: number; y: number; width: number; height: number }[];
  overlaps: number;
  outside: number;
}

/**
 * Measures the painted glyph boxes of a text element, not the element box.
 * A zero-width flex cell can have an empty box while its text spills under a
 * neighbouring tag, so box-vs-box assertions are green on a broken layout.
 * The Range technique mirrors `helpers/modal-axis.ts`.
 */
export async function measureTextInk(
  page: Page,
  tagTestId: string,
  textTestId: string,
): Promise<InkMeasurement | null> {
  return await page.evaluate(
    ({ tagTestId, textTestId }) => {
      const tag = document.querySelector(`[data-testid="${tagTestId}"]`);
      const text = document.querySelector(`[data-testid="${textTestId}"]`);
      if (!tag || !text) return null;
      const tagRect = tag.getBoundingClientRect();
      const box = text.getBoundingClientRect();
      const walker = document.createTreeWalker(text, NodeFilter.SHOW_TEXT);
      const inkRects: InkMeasurement["inkRects"] = [];
      let node: Node | null;
      while ((node = walker.nextNode())) {
        if (!(node.textContent ?? "").trim()) continue;
        const range = document.createRange();
        range.selectNodeContents(node);
        for (const rect of Array.from(range.getClientRects())) {
          inkRects.push({
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
          });
        }
      }
      const overlaps = inkRects.filter(
        (ink) =>
          ink.x < tagRect.right - 1 &&
          ink.x + ink.width > tagRect.left + 1 &&
          ink.y < tagRect.bottom - 1 &&
          ink.y + ink.height > tagRect.top + 1,
      ).length;
      const outside = inkRects.filter(
        (ink) =>
          ink.x < box.left - 1 ||
          ink.x + ink.width > box.right + 1 ||
          ink.y < box.top - 1 ||
          ink.y + ink.height > box.bottom + 1,
      ).length;
      return {
        tag: {
          x: tagRect.x,
          y: tagRect.y,
          width: tagRect.width,
          height: tagRect.height,
        },
        textBox: {
          x: box.x,
          y: box.y,
          width: box.width,
          height: box.height,
        },
        inkRects,
        overlaps,
        outside,
      };
    },
    { tagTestId, textTestId },
  );
}
