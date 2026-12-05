import type { Page } from "@playwright/test";

export interface ImportRowMeasurement {
  name: string;
  count: { right: number };
  words: { left: number; right: number };
  countLines: number;
  wordLines: number;
}

/**
 * Reads the visible accordion rows of the import summary using the test ids
 * the component already exposes (`summary-step-type-count-*` / `-words-*`).
 */
export async function measureImportRows(
  page: Page,
): Promise<ImportRowMeasurement[]> {
  return await page.evaluate(() => {
    const headers = Array.from(
      document.querySelectorAll<HTMLElement>(
        '[data-testid="summary-step-accordion-header"]',
      ),
    );
    return headers.map((header) => {
      const count = Array.from(header.querySelectorAll<HTMLElement>("*")).find(
        (node) => node.dataset.testid?.startsWith("summary-step-type-count-"),
      );
      const words = Array.from(header.querySelectorAll<HTMLElement>("*")).find(
        (node) => node.dataset.testid?.startsWith("summary-step-words-"),
      );
      const lineCount = (node: HTMLElement | undefined) => {
        if (!node) return 0;
        const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
        const rows = new Set<number>();
        let current: Node | null;
        while ((current = walker.nextNode())) {
          if (!(current.textContent ?? "").trim()) continue;
          const range = document.createRange();
          range.selectNodeContents(current);
          for (const rect of Array.from(range.getClientRects())) {
            rows.add(Math.round(rect.y));
          }
        }
        return rows.size;
      };
      const countBox = count?.getBoundingClientRect();
      const wordsBox = words?.getBoundingClientRect();
      return {
        name: header.textContent?.trim().slice(0, 24) ?? "",
        count: { right: countBox?.right ?? NaN },
        words: {
          left: wordsBox?.left ?? NaN,
          right: wordsBox?.right ?? NaN,
        },
        countLines: lineCount(count),
        wordLines: lineCount(words),
      };
    });
  });
}
