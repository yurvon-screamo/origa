// Hint measurement split into two self-contained page.evaluate passes
// (geometry / contrast), extracted without behavior change (uwuwu#3493).
// Each evaluate callback stays self-contained: no module-scope closures.
import type { Page } from "@playwright/test";

import type { HintMeasure } from "./kbd_hints.steps.ts";

type Rgba = [number, number, number, number];
type Rgb = [number, number, number];

async function measureHintGeometry(page: Page) {
  return page.evaluate(() => {
    // Right edge of the label glyphs that precede the hint inside its
    // button on the hint's own visual line (Range over the real text
    // nodes), plus the bottom of all preceding label glyphs: at narrow
    // widths a multiline button legitimately wraps the hint onto the
    // next line, where a gap is not the right measure (uwuwu#2254 C1).
    // Nulls when no label glyph precedes the hint.
    const labelExtent = (
      button: HTMLElement,
      hint: HTMLElement,
      hintRect: DOMRect,
    ): { right: number | null; maxBottom: number | null } => {
      const preceding = Node.DOCUMENT_POSITION_FOLLOWING;
      const walker = document.createTreeWalker(button, NodeFilter.SHOW_TEXT);
      let right: number | null = null;
      let maxBottom: number | null = null;
      let textNode = walker.nextNode();
      while (textNode) {
        const isLabelGlyph =
          !hint.contains(textNode) &&
          (textNode.compareDocumentPosition(hint) & preceding) !== 0 &&
          (textNode.textContent ?? "").trim() !== "";
        if (isLabelGlyph) {
          const range = document.createRange();
          range.selectNodeContents(textNode);
          for (const rect of range.getClientRects()) {
            maxBottom =
              maxBottom === null
                ? rect.bottom
                : Math.max(maxBottom, rect.bottom);
            const onHintLine =
              rect.bottom > hintRect.top && rect.top < hintRect.bottom;
            if (onHintLine) {
              right = right === null ? rect.right : Math.max(right, rect.right);
            }
          }
        }
        textNode = walker.nextNode();
      }
      return { right, maxBottom };
    };
    const isVisible = (hint: HTMLElement): boolean => {
      const rect = hint.getBoundingClientRect();
      const style = getComputedStyle(hint);
      return (
        rect.width > 0 &&
        style.display !== "none" &&
        style.visibility !== "hidden"
      );
    };
    const measureHint = (hint: HTMLElement) => {
      const button = hint.closest("button");
      const hintRect = hint.getBoundingClientRect();
      // A long hint can itself wrap into several line fragments: the gap
      // is measured to its first fragment, not the union box whose
      // left edge belongs to the last fragment.
      const hintRange = document.createRange();
      hintRange.selectNodeContents(hint);
      const fragments = [...hintRange.getClientRects()].sort(
        (a, b) => a.top - b.top || a.left - b.left,
      );
      const hintFirst = fragments[0] ?? hintRect;
      const style = getComputedStyle(hint);
      const corner = style.position === "absolute";
      let gap: number | null = null;
      let rightInset: number | null = null;
      let fontSize: number | null = null;
      let hintBelowLabel = false;
      if (button) {
        fontSize = Number.parseFloat(getComputedStyle(button).fontSize);
        if (corner) {
          rightInset = button.getBoundingClientRect().right - hintRect.right;
        } else {
          const extent = labelExtent(button, hint, hintFirst);
          gap = extent.right === null ? null : hintFirst.left - extent.right;
          hintBelowLabel =
            extent.maxBottom !== null && hintFirst.top >= extent.maxBottom - 1;
        }
      }
      return {
        buttonTestId: button?.getAttribute("data-testid") ?? null,
        hintText: (hint.textContent ?? "").trim(),
        inButton: button !== null,
        corner,
        gap,
        gapThreshold: fontSize === null ? null : fontSize * 0.25,
        hintBelowLabel,
        rightInset,
        fontSize,
      };
    };
    return [...document.querySelectorAll<HTMLElement>(".kbd-hint")]
      .filter(isVisible)
      .map(measureHint);
  });
}

async function measureHintContrast(page: Page): Promise<number[]> {
  return page.evaluate(() => {
    type Rgba = [number, number, number, number];
    type Rgb = [number, number, number];
    const parse = (value: string): Rgba => {
      const m = value.match(/[\d.]+/g) ?? [];
      return [
        Number(m[0] ?? 0),
        Number(m[1] ?? 0),
        Number(m[2] ?? 0),
        m.length > 3 ? Number(m[3]) : 1,
      ];
    };
    const blendSrgb = (fg: Rgba, bg: Rgb): Rgb => [
      fg[0] * fg[3] + bg[0] * (1 - fg[3]),
      fg[1] * fg[3] + bg[1] * (1 - fg[3]),
      fg[2] * fg[3] + bg[2] * (1 - fg[3]),
    ];
    const luminance = (rgb: Rgb): number => {
      const channel = (v: number): number => {
        const s = v / 255;
        return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      };
      return (
        0.2126 * channel(rgb[0]) +
        0.7152 * channel(rgb[1]) +
        0.0722 * channel(rgb[2])
      );
    };
    const contrastOf = (a: Rgb, b: Rgb): number => {
      const light = Math.max(luminance(a), luminance(b));
      const dark = Math.min(luminance(a), luminance(b));
      return (light + 0.05) / (dark + 0.05);
    };
    // Effective background under the hint: composite ancestor backgrounds
    // from the nearest one upwards over an opaque white base; the alpha
    // the hint itself paints with includes its own opacity chain up to
    // the ancestor that first turns opaque.
    const effective = (hint: HTMLElement) => {
      const fg = parse(getComputedStyle(hint).color);
      let alpha = fg[3];
      const layers: Rgba[] = [];
      let node: HTMLElement | null = hint;
      while (node && alpha > 0) {
        const style = getComputedStyle(node);
        alpha *= Number(style.opacity);
        if (node !== hint) {
          const bg = parse(style.backgroundColor);
          if (bg[3] > 0) layers.push(bg);
          if (bg[3] >= 1) break;
        }
        node = node.parentElement;
      }
      let bg: Rgb = [255, 255, 255];
      for (let i = layers.length - 1; i >= 0; i--) {
        bg = blendSrgb(layers[i], bg);
      }
      return contrastOf(blendSrgb([fg[0], fg[1], fg[2], alpha], bg), bg);
    };
    const isVisible = (hint: HTMLElement): boolean => {
      const rect = hint.getBoundingClientRect();
      const style = getComputedStyle(hint);
      return (
        rect.width > 0 &&
        style.display !== "none" &&
        style.visibility !== "hidden"
      );
    };
    return [...document.querySelectorAll<HTMLElement>(".kbd-hint")]
      .filter(isVisible)
      .map((hint) => effective(hint));
  });
}

/**
 * Measure every visible `.kbd-hint` on the page (uwuwu#2254): the gap
 * between the button label and the hint bracket, and the WCAG contrast
 * blended with the effective background. Thresholds are fixed by formula
 * before the first run: gap >= 0.25 of the button font-size,
 * contrast >= 4.5 (enforced by the caller).
 */
export async function measureHints(page: Page): Promise<HintMeasure[]> {
  const geometry = await measureHintGeometry(page);
  const contrast = await measureHintContrast(page);
  return geometry.map((row, i) => ({ ...row, contrast: contrast[i] }));
}
