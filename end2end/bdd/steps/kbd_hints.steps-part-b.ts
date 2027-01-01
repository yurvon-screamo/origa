// Hint measurement split into self-contained page.evaluate passes
// (label extents / geometry / contrast), extracted without behavior
// change (uwuwu#3493). Each evaluate callback stays self-contained:
// no module-scope closures (Playwright serializes the callback).
import type { Page } from "@playwright/test";

import type { HintMeasure } from "./kbd_hints.steps.ts";
import { measureHintContrast } from "./kbd_hints.steps-part-c.ts";
import { measureLabelExtents } from "./kbd_hints.steps-part-d.ts";

async function measureHintGeometry(page: Page) {
  const extents = await measureLabelExtents(page);
  return page.evaluate((extents) => {
    const isVisible = (hint: HTMLElement): boolean => {
      const rect = hint.getBoundingClientRect();
      const style = getComputedStyle(hint);
      return (
        rect.width > 0 &&
        style.display !== "none" &&
        style.visibility !== "hidden"
      );
    };
    const measureHint = (hint: HTMLElement, index: number) => {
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
          const extent = extents[index];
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
  }, extents);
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
