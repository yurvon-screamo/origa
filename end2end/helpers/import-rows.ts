import type { Page } from "@playwright/test";

export interface ImportRowMeasurement {
  name: string;
  nameToCountGap: number;
  countRight: number;
  countLines: number;
  brokenNameWords: string[];
  nameWordCount: number;
}

interface RowGeometry {
  name: string;
  nameId: string;
  nameToCountGap: number;
  countRight: number;
  countLines: number;
}

async function readGeometry(page: Page): Promise<RowGeometry[]> {
  return await page.evaluate(() => {
    const nodes = (node: Element) => {
      const found: Text[] = [];
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      let current: Node | null;
      while ((current = walker.nextNode())) found.push(current as Text);
      return found;
    };
    const lines = (node: Element | undefined) => {
      if (!node) return 0;
      const rows = nodes(node).flatMap((text) => {
        if (!text.textContent?.trim()) return [];
        const range = document.createRange();
        range.selectNodeContents(text);
        return Array.from(range.getClientRects());
      });
      return new Set(rows.map((rect) => Math.round(rect.y))).size;
    };
    const find = (header: Element, prefix: string) =>
      Array.from(header.querySelectorAll<HTMLElement>("*")).find((node) =>
        node.dataset.testid?.startsWith(prefix),
      );
    const gap = (left: Element | undefined, right: Element | undefined) =>
      left && right
        ? right.getBoundingClientRect().left -
          left.getBoundingClientRect().right
        : NaN;
    return Array.from(
      document.querySelectorAll<HTMLElement>(
        '[data-testid="summary-step-accordion-header"]',
      ),
    ).map((header) => {
      const name = find(header, "summary-step-name-");
      const count = find(header, "summary-step-type-count-");
      // The per-type word count left the accordion header in
      // uwuwu#2648 (totals live in the summary heading): the set
      // count is the row's only right column now.
      return {
        name: name?.textContent?.trim().slice(0, 24) ?? "",
        nameId: name?.getAttribute("data-testid") ?? "",
        nameToCountGap: gap(name, count),
        countRight: count?.getBoundingClientRect().right ?? NaN,
        countLines: lines(count),
      };
    });
  });
}

interface WordIntegrity {
  total: number;
  broken: string[];
}

async function readWordIntegrity(
  page: Page,
): Promise<Record<string, WordIntegrity>> {
  return await page.evaluate(() => {
    const result: Record<string, WordIntegrity> = {};
    document
      .querySelectorAll<HTMLElement>('[data-testid^="summary-step-name-"]')
      .forEach((name) => {
        const words: WordIntegrity = { total: 0, broken: [] };
        const walker = document.createTreeWalker(name, NodeFilter.SHOW_TEXT);
        let current: Node | null;
        while ((current = walker.nextNode())) {
          const text = current as Text;
          const pattern = /\S+/g;
          let match: RegExpExecArray | null;
          while ((match = pattern.exec(text.textContent ?? ""))) {
            const range = document.createRange();
            range.setStart(text, match.index);
            range.setEnd(text, match.index + match[0].length);
            words.total += 1;
            if (range.getClientRects().length > 1) words.broken.push(match[0]);
          }
        }
        result[name.getAttribute("data-testid") ?? ""] = words;
      });
    return result;
  });
}

/** Geometry and word integrity of the import summary rows. */
export async function measureImportRows(
  page: Page,
): Promise<ImportRowMeasurement[]> {
  const geometry = await readGeometry(page);
  const integrity = await readWordIntegrity(page);
  return geometry.map((row) => {
    const words = integrity[row.nameId] ?? { total: 0, broken: [] };
    return {
      name: row.name,
      nameToCountGap: row.nameToCountGap,
      countRight: row.countRight,
      countLines: row.countLines,
      brokenNameWords: words.broken,
      nameWordCount: words.total,
    };
  });
}
