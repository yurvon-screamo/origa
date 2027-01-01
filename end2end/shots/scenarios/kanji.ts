import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAnimations } from "./animation-wait.ts";
import { waitForAppReady } from "./simple-page.ts";

/** The kanji list and its add drawer. */
export const kanjiScenario: ShotScenario = {
  ...descriptors["kanji"],
  async run({ page, viewport }, sink) {
    await page.goto("/kanji");
    await expect(page.getByTestId("kanji-page")).toBeVisible({
      timeout: 60_000,
    });
    await waitForAppReady(page);
    await sink.shot("kanji-list", { marker: "kanji-page" });
    await page.getByTestId("kanji-add-btn").click();
    const drawer = page.getByTestId("kanji-add-drawer");
    await expect(drawer).toBeVisible({ timeout: 15_000 });
    await waitForAnimations(drawer);
    // The previous click leaves the cursor on the drawer's "add"
    // button; its hover style changes the baseline frame. Park the
    // cursor outside the drawer before capturing.
    await page.mouse.move(2, 2);
    await page.waitForTimeout(100);
    await sink.shot("kanji-add-drawer", { marker: "kanji-add-drawer" });

    await page.keyboard.press("Escape");
    await page.getByTestId("kanji-card-item").first().click();
    // uwuwu#3447: the detail has no tab strip any more — the mobile
    // overview carries the stroke-order reference inline.
    if (viewport === "mobile") {
      await expect(page.getByTestId("kanji-detail")).toBeVisible({
        timeout: 30_000,
      });
      await expect(page.locator(".kanji-vocab-item").first()).toBeAttached({
        timeout: 30_000,
      });
      await sink.shot("kanji-detail-overview", {
        fullPage: true,
        marker: "kanji-detail",
      });
    }
  },
};
