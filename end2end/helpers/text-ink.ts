import type { Page } from "@playwright/test";
import { INK_TOLERANCE_PX, type Rect } from "./text-geometry.ts";

export interface InkMeasurement {
  tag: Rect;
  textBox: Rect;
  inkRects: Rect[];
  overlaps: number;
  outside: number;
}

/**
 * Measures the painted glyph boxes of a text element, not the element box.
 * A zero-width flex cell can have an empty box while its text spills under a
 * neighbouring tag, so box-vs-box assertions are green on a broken layout.
 * The Range walk is duplicated inside evaluate on purpose: page.evaluate
 * serialises its callback, so imported DOM helpers cannot be referenced.
 */
export async function measureTextInk(
  page: Page,
  tagPrefix: string,
  textPrefix: string,
): Promise<InkMeasurement | null> {
  await page.locator(`[data-testid^="${tagPrefix}"]`).first().waitFor();
  await page.locator(`[data-testid^="${textPrefix}"]`).first().waitFor();
  return await page.evaluate(
    ({ tagPrefix, textPrefix, tolerance }) => {
      const tag = document.querySelector(`[data-testid^="${tagPrefix}"]`);
      const text = document.querySelector(`[data-testid^="${textPrefix}"]`);
      if (!tag || !text) return null;
      const tagRect = tag.getBoundingClientRect();
      const box = text.getBoundingClientRect();
      const inkRects: {
        x: number;
        y: number;
        width: number;
        height: number;
      }[] = [];
      const walker = document.createTreeWalker(text, NodeFilter.SHOW_TEXT);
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
      const toRect = (rect: DOMRect) => ({
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
      });
      const overlaps = inkRects.filter(
        (ink) =>
          ink.x < tagRect.right - tolerance &&
          ink.x + ink.width > tagRect.left + tolerance &&
          ink.y < tagRect.bottom - tolerance &&
          ink.y + ink.height > tagRect.top + tolerance,
      ).length;
      const outside = inkRects.filter(
        (ink) =>
          ink.x < box.left - tolerance ||
          ink.x + ink.width > box.right + tolerance ||
          ink.y < box.top - tolerance ||
          ink.y + ink.height > box.bottom + tolerance,
      ).length;
      return {
        tag: toRect(tagRect),
        textBox: toRect(box),
        inkRects,
        overlaps,
        outside,
      };
    },
    { tagPrefix, textPrefix, tolerance: INK_TOLERANCE_PX },
  );
}
