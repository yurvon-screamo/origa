import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";

/**
 * The home accuracy chart (fl2O037UR7) with live data.
 *
 * The chart sits below the status cards, so the capture scrolls it into
 * view: the shot frames the chart with the tail of the status card above
 * it. (A full-page shot is useless here — the seeded profile marks the
 * whole corpus studied today, so StudiedTodayList alone is tens of
 * thousands of pixels tall.) The mobile frame keeps the fixed tab bar:
 * the shot shows the screen as the user sees it, with no injected CSS.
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

    // Frame the accuracy chart itself: the marker requires at least
    // 80% of the chart box inside the viewport, so the chart is
    // scrolled to the centre of the frame.
    await chart.evaluate((el) => {
      el.scrollIntoView({ block: "center" });
    });

    await waitForSyncToastToDisappear(page);

    // No style injection here: the mobile tab bar is part of the screen
    // the user sees. The chart is centered, so the bar does not cover the
    // marker; hiding it would make the frame a state no user has.
    await sink.shot("accuracy-chart", { marker: "home-accuracy-chart" });
  },
};
