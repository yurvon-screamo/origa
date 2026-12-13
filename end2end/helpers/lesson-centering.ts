import { expect, type Page } from "@playwright/test";

/**
 * Short-state centering guard (uwuwu#2262): the content block identified by
 * `testId` must be centered in the lesson-card area below the lesson
 * header, not pinned to the top of the tall column. The measured content
 * is the union of the block's direct children, so a block that grows to
 * fill the column (flex-1) is judged by its visible content, not its box.
 */
export async function expectCenteredInLessonCard(page: Page, testId: string) {
  const m = await page.evaluate((id) => {
    const root = document.querySelector(`[data-testid="${id}"]`)!;
    const card = document.querySelector('[data-testid="lesson-card"]')!;
    const header = document.querySelector('[data-testid="lesson-header"]');
    let top = Number.POSITIVE_INFINITY;
    let bottom = Number.NEGATIVE_INFINITY;
    for (const child of Array.from(root.children)) {
      const r = child.getBoundingClientRect();
      top = Math.min(top, r.top);
      bottom = Math.max(bottom, r.bottom);
    }
    const areaTop = header
      ? header.getBoundingClientRect().bottom
      : card.getBoundingClientRect().top;
    const areaBottom = card.getBoundingClientRect().bottom;
    return {
      centerOffset: Math.abs((top + bottom) / 2 - (areaTop + areaBottom) / 2),
      width: window.innerWidth,
    };
  }, testId);
  const tolerance = m.width < 640 ? 32 : 48;
  expect(
    m.centerOffset,
    `${testId} center offset ${m.centerOffset.toFixed(1)}px > ${tolerance}px tolerance`,
  ).toBeLessThanOrEqual(tolerance);
}
