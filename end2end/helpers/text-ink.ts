import type { Page } from "@playwright/test";
import { INK_TOLERANCE_PX, type Rect } from "./text-geometry.ts";

export interface InkMeasurement {
  tag: Rect;
  textBox: Rect;
  inkRects: Rect[];
  overlaps: number;
  outside: number;
}

/** The mobile grammar hero card has no test id; the raw CSS stays in the helper. */
export const GRAMMAR_HERO_CARD_SELECTOR = ".grammar-detail-hero-card";

export interface InkOptions {
  /**
   * CSS selector of the ancestor whose EVERY text row must clear the tag.
   * Some risky rows have no data-testid (the JP grammar form), so measuring
   * only the marked element would miss a tag placed over the unmarked row.
   * The raw selector stays in the helper, not in a steps file.
   */
  cardSelector?: string;
}

interface RawInk {
  tag: Rect;
  textBox: Rect;
  inkRects: Rect[];
}

interface ReadArgs {
  tagPrefix: string;
  textPrefix: string;
  cardSelector: string | null;
}

/** Serialised by Playwright into the page; no outer scope is available. */
function readInk({
  tagPrefix,
  textPrefix,
  cardSelector,
}: ReadArgs): RawInk | null {
  const tag = document.querySelector(`[data-testid^="${tagPrefix}"]`);
  const text = document.querySelector(`[data-testid^="${textPrefix}"]`);
  if (!tag || !text) return null;
  const scope = cardSelector ? text.closest(cardSelector) : text;
  if (!scope) return null;
  const rects: Rect[] = [];
  const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      if (tag.contains(node)) return NodeFilter.FILTER_REJECT;
      return (node.textContent ?? "").trim()
        ? NodeFilter.FILTER_ACCEPT
        : NodeFilter.FILTER_REJECT;
    },
  });
  let node: Node | null;
  while ((node = walker.nextNode())) {
    const range = document.createRange();
    range.selectNodeContents(node);
    for (const rect of Array.from(range.getClientRects())) {
      rects.push({
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
      });
    }
  }
  const toRect = (rect: DOMRect): Rect => ({
    x: rect.x,
    y: rect.y,
    width: rect.width,
    height: rect.height,
  });
  return {
    tag: toRect(tag.getBoundingClientRect()),
    textBox: toRect(scope.getBoundingClientRect()),
    inkRects: rects,
  };
}

/**
 * Measures the painted glyph boxes of a text element, not the element box.
 * A zero-width flex cell can have an empty box while its text spills under a
 * neighbouring tag, so box-vs-box assertions are green on a broken layout.
 * The DOM walk is a standalone function because page.evaluate serialises it,
 * so imported helpers cannot be referenced from inside the browser.
 */
export async function measureTextInk(
  page: Page,
  tagPrefix: string,
  textPrefix: string,
  options: InkOptions = {},
): Promise<InkMeasurement | null> {
  await page.locator(`[data-testid^="${tagPrefix}"]`).first().waitFor();
  await page.locator(`[data-testid^="${textPrefix}"]`).first().waitFor();
  const raw = await page.evaluate(readInk, {
    tagPrefix,
    textPrefix,
    cardSelector: options.cardSelector ?? null,
  });
  if (!raw) return null;
  const { tag, textBox, inkRects } = raw;
  const tolerance = INK_TOLERANCE_PX;
  const overlaps = inkRects.filter(
    (ink) =>
      ink.x < tag.x + tag.width - tolerance &&
      ink.x + ink.width > tag.x + tolerance &&
      ink.y < tag.y + tag.height - tolerance &&
      ink.y + ink.height > tag.y + tolerance,
  ).length;
  const outside = inkRects.filter(
    (ink) =>
      ink.x < textBox.x - tolerance ||
      ink.x + ink.width > textBox.x + textBox.width + tolerance ||
      ink.y < textBox.y - tolerance ||
      ink.y + ink.height > textBox.y + textBox.height + tolerance,
  ).length;
  return { tag, textBox, inkRects, overlaps, outside };
}
