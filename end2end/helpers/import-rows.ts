import type { Page } from "@playwright/test";

export interface ImportRowMeasurement {
  name: string;
  nameToCountGap: number;
  countToWordsGap: number;
  wordsRight: number;
  countLines: number;
  wordLines: number;
  brokenNameWords: string[];
}

/**
 * Reads the visible accordion rows of the import summary using the test ids
 * the component exposes (`summary-step-name-*`, `summary-step-type-count-*`,
 * `summary-step-words-*`). The Range walks are inlined because page.evaluate
 * serialises its callback.
 */
export async function measureImportRows(
  page: Page,
): Promise<ImportRowMeasurement[]> {
  return await page.evaluate(() => {
    const find = (header: HTMLElement, prefix: string) =>
      Array.from(header.querySelectorAll<HTMLElement>("*")).find((node) =>
        node.dataset.testid?.startsWith(prefix),
      );
    const lines = (node: HTMLElement | undefined) => {
      if (!node) return 0;
      const rows = new Set<number>();
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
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
    const brokenWords = (node: HTMLElement | undefined) => {
      if (!node) return [];
      const broken: string[] = [];
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      let current: Node | null;
      while ((current = walker.nextNode())) {
        const text = current.textContent ?? "";
        const pattern = /\S+/g;
        let match: RegExpExecArray | null;
        while ((match = pattern.exec(text))) {
          const range = document.createRange();
          range.setStart(current, match.index);
          range.setEnd(current, match.index + match[0].length);
          if (range.getClientRects().length > 1) broken.push(match[0]);
        }
      }
      return broken;
    };
    const headers = Array.from(
      document.querySelectorAll<HTMLElement>(
        '[data-testid="summary-step-accordion-header"]',
      ),
    );
    return headers.map((header) => {
      const name = find(header, "summary-step-name-");
      const count = find(header, "summary-step-type-count-");
      const words = find(header, "summary-step-words-");
      const nameBox = name?.getBoundingClientRect();
      const countBox = count?.getBoundingClientRect();
      const wordsBox = words?.getBoundingClientRect();
      return {
        name: name?.textContent?.trim().slice(0, 24) ?? "",
        nameToCountGap:
          nameBox && countBox ? countBox.left - nameBox.right : NaN,
        countToWordsGap:
          countBox && wordsBox ? wordsBox.left - countBox.right : NaN,
        wordsRight: wordsBox?.right ?? NaN,
        countLines: lines(count),
        wordLines: lines(words),
        brokenNameWords: brokenWords(name),
      };
    });
  });
}
