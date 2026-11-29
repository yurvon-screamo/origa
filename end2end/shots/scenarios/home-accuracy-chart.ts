import { expect } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";

/**
 * The home accuracy chart (fl2O037UR7) with live data.
 *
 * The chart sits below the status cards, so the capture scrolls it into
 * view: the shot frames the chart with the tail of the status card above
 * it. (A full-page shot is useless here — the seeded profile marks the
 * whole corpus studied today, so StudiedTodayList alone is tens of
 * thousands of pixels tall.) On a narrow viewport the fixed tab bar
 * covers the bottom of the frame — it is hidden for the capture.
 *
 * The profile behind the screen is a seeded typical user (see the
 * `onboarded-history` preset) — its daily history draws the line.
 */
export const homeAccuracyChartScenario: ShotScenario = {
  ...descriptors["home-accuracy-chart"],
  async run({ page }, sink) {
    // The charts live inside the collapsed «Статистика» accordion —
    // expand it first.
    await page.getByTestId("home-stats-toggle").click();
    const chart = page.getByTestId("home-accuracy-chart-chart");
    await expect(chart).toBeVisible({ timeout: 120_000 });

    // The obligation is the accuracy chart itself: scroll to it, not
    // to the accordion header. A header-anchored frame leaves the
    // chart and its axis below the fold.
    await chart.evaluate((el) => {
      const top = el.getBoundingClientRect().top + window.scrollY - 90;
      window.scrollTo({ top });
    });
    await page.waitForTimeout(300);

    await waitForSyncToastToDisappear(page);

    const viewport = page.viewportSize();
    if (viewport && viewport.width < 500) {
      await page.addStyleTag({
        content: ".bottom-tab-bar { display: none !important; }",
      });
      await page.waitForTimeout(300);
    }
    await sink.shot("accuracy-chart");
  },
};
