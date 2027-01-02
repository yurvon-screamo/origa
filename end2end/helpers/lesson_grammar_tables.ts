import type { Page } from "@playwright/test";

import { brokenKinsokuLines, measureCellLines } from "./kinsoku_lines.ts";
import { countSplitWords } from "./kinsoku_segments.ts";

export interface LessonTable {
  scope: string;
  hasScrollWrapper: boolean;
  tableWidth: number;
  wrapperWidth: number | null;
  wrapperScrollWidth: number | null;
  wrapperOverflowX: string | null;
  cardWidth: number;
  overflowsCard: boolean;
  documentWidth: number;
  viewportWidth: number;
  splitWords: number;
  kinsoku: string[];
}

async function tablesOnScope(page: Page, scope: string) {
  return page.evaluate((scope) => {
    const root = document.querySelector<HTMLElement>(
      `[data-testid="${scope}"]`,
    );
    if (!root) return [];
    const card = root.getBoundingClientRect();
    return [...root.querySelectorAll("table")].map((table) => {
      let wrapper: HTMLElement | null = table.parentElement;
      while (
        wrapper &&
        !wrapper.parentElement?.classList.contains("markdown-table-scroll")
      ) {
        wrapper = wrapper.parentElement;
      }
      const box = (wrapper ?? table).getBoundingClientRect();
      return {
        scope,
        hasScrollWrapper: wrapper !== null,
        tableWidth: Math.round(table.getBoundingClientRect().width),
        wrapperWidth: wrapper ? wrapper.clientWidth : null,
        wrapperScrollWidth: wrapper ? wrapper.scrollWidth : null,
        wrapperOverflowX: wrapper ? getComputedStyle(wrapper).overflowX : null,
        cardWidth: Math.round(card.width),
        overflowsCard: box.right > card.right + 1 || box.left < card.left - 1,
        documentWidth: document.documentElement.scrollWidth,
        viewportWidth: document.documentElement.clientWidth,
      };
    });
  }, scope);
}

/** Walk the lesson hand and measure the wide table on both grammar surfaces. */
export async function walkLessonGrammarTables(
  page: Page,
): Promise<{ seen: string[]; found: LessonTable[] }> {
  const slide = page.getByTestId("acquaintance-grammar-slide");
  const details = page.getByTestId("acquaintance-grammar-details");
  const next = page.getByTestId("acquaintance-next-btn");
  const reveal = page.getByTestId("acquaintance-reveal-btn");
  const done = page
    .getByTestId("acquaintance-completed")
    .or(page.getByTestId("lesson-complete-screen"));
  const seen: string[] = [];
  const found: LessonTable[] = [];

  for (let i = 0; i < 60 && seen.length < 2; i++) {
    if (await done.isVisible().catch(() => false)) break;
    for (const [id, root] of [
      ["presentation", slide],
      ["details", details],
    ] as const) {
      if (seen.includes(id) || !(await root.isVisible().catch(() => false))) {
        continue;
      }
      const table = root.locator("table").first();
      if ((await root.locator("table").count()) === 0 && id === "details") {
        await root
          .locator("button")
          .first()
          .click({ timeout: 2_000 })
          .catch(() => undefined);
      }
      await table
        .waitFor({ state: "visible", timeout: 8_000 })
        .catch(() => undefined);
      if (!(await table.isVisible().catch(() => false))) continue;
      const scopeId = (await root.getAttribute("data-testid")) ?? id;
      seen.push(id);
      // Measure while the surface is mounted: after the walk moves on, the
      // earlier slide is detached and its locator can no longer run.
      const { lines } = await measureCellLines(root);
      const splitWords = await countSplitWords(root);
      const kinsoku = brokenKinsokuLines(lines);
      for (const table of await tablesOnScope(page, scopeId)) {
        found.push({ ...table, splitWords, kinsoku });
      }
      break;
    }
    if (seen.length >= 2) break;
    if (await reveal.isVisible().catch(() => false)) {
      await reveal.click({ timeout: 2_000 }).catch(() => undefined);
      continue;
    }
    await next.click({ timeout: 2_000 }).catch(() => undefined);
    await Promise.race([
      slide.waitFor({ state: "visible", timeout: 3_000 }),
      details.waitFor({ state: "visible", timeout: 3_000 }),
      done.waitFor({ state: "visible", timeout: 3_000 }),
    ]).catch(() => undefined);
  }
  return { seen, found };
}
