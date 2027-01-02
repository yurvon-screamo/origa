/**
 * Home chart label geometry: measure the axis label boxes of the
 * accuracy/activity charts in the browser and assert pairwise
 * non-overlap between label groups.
 */
import { expect, type Page } from "@playwright/test";

export interface ChartBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export async function chartLabelGeometry(page: Page) {
  return page.evaluate(() => {
    const roots = [
      ...document.querySelectorAll<HTMLElement>(
        '[data-testid="home-accuracy-chart"], [data-testid="home-activity-chart"]',
      ),
    ];
    const boxes = (root: Element, testId: string) =>
      [
        ...root.querySelectorAll<SVGTextElement>(`[data-testid="${testId}"]`),
      ].map((el) => {
        const box = el.getBBox();
        const screen = el.getBoundingClientRect();
        return {
          left: box.x,
          top: box.y,
          right: box.x + box.width,
          bottom: box.y + box.height,
          text: el.textContent?.trim() ?? "",
          screenHeight: screen.height,
        };
      });
    const polylines = (root: Element) =>
      [...root.querySelectorAll<SVGPolylineElement>("polyline")].map((el) => {
        const box = el.getBBox();
        return {
          left: box.x,
          top: box.y,
          right: box.x + box.width,
          bottom: box.y + box.height,
        };
      });
    return {
      viewportWidth: document.documentElement.clientWidth,
      documentWidth: document.documentElement.scrollWidth,
      charts: roots.map((root) => {
        const svg = root.querySelector("svg");
        const viewBox = svg?.viewBox;
        return {
          testId: root.getAttribute("data-testid") ?? "",
          lines: polylines(root),
          x: boxes(root, "chart-x-label"),
          y: boxes(root, "chart-y-label"),
          emptyText:
            root
              .querySelector('[data-testid="chart-empty-text"]')
              ?.textContent?.trim() ?? null,
          text: root.textContent?.trim() ?? "",
          width: viewBox?.baseVal.width ?? 0,
          height: viewBox?.baseVal.height ?? 0,
        };
      }),
    };
  });
}

export function assertNoOverlaps(
  a: ChartBox[],
  b: ChartBox[],
  label: string,
  sameGroup = false,
) {
  for (const [index, first] of a.entries()) {
    for (const [otherIndex, second] of b.entries()) {
      if (sameGroup && otherIndex <= index) continue;
      const overlaps =
        first.left < second.right &&
        second.left < first.right &&
        first.top < second.bottom &&
        second.top < first.bottom;
      expect(overlaps, `${label}: ${first.left} × ${second.left}`).toBe(false);
    }
  }
}
