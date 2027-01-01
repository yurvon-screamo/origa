// Label-extent pass of the kbd-hint measurement, extracted without behavior change (uwuwu#3493).
import type { Page } from "@playwright/test";

export async function measureLabelExtents(page: Page) {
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
    const extentOf = (hint: HTMLElement) => {
      const button = hint.closest("button");
      if (!button) return { right: null, maxBottom: null };
      const hintRect = hint.getBoundingClientRect();
      const hintRange = document.createRange();
      hintRange.selectNodeContents(hint);
      const fragments = [...hintRange.getClientRects()].sort(
        (a, b) => a.top - b.top || a.left - b.left,
      );
      return labelExtent(button, hint, fragments[0] ?? hintRect);
    };
    return [...document.querySelectorAll<HTMLElement>(".kbd-hint")]
      .filter(isVisible)
      .map(extentOf);
  });
}
