import { expect } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The add-words drawer and its input modes.
 *
 * The four input tabs are visited BEFORE the analysis: after it the
 * drawer moves to the preview stage, where the tab strip is not
 * rendered at all (add_words_preview_modal.rs — only the Input and
 * Analyzing stages mount `Tabs`), and a tab click there waits out the
 * whole test timeout (the hang from uwuwu#1761). Each tab screen is
 * framed on its own element, not on the drawer shell, so a wrong stage
 * cannot pass the marker.
 */
export const wordsAddScenario: ShotScenario = {
  ...descriptors["words-add"],
  async run({ page }, sink) {
    await page.goto("/words");
    await expect(page.getByTestId("words-add-btn")).toBeVisible({
      timeout: 60_000,
    });
    await page.getByTestId("words-add-btn").click();
    await expect(page.getByTestId("words-add-drawer")).toBeVisible({
      timeout: 15_000,
    });
    await sink.shot("words-add-input", { marker: "words-add-drawer" });

    // The Anki tab content carries its own root marker; the image tab
    // proves itself on its always-rendered picker button.
    await page.getByTestId("words-add-tabs-anki").click();
    await expect(page.getByTestId("words-drawer-anki")).toBeVisible({
      timeout: 10_000,
    });
    await sink.shot("words-add-anki", { marker: "words-drawer-anki" });

    // The image tab: the native picker button renders desktop-Tauri
    // only (native_file_button.rs), so in the browser build the drop
    // zone hosting the image file input is the sanctioned css selector
    // (the input itself is visually hidden).
    await page.getByTestId("words-add-tabs-image").click();
    const imageDropZone = page.locator(
      '[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept^="image"])',
    );
    await expect(imageDropZone).toBeVisible({ timeout: 10_000 });
    await sink.shot("words-add-image", {
      marker:
        'css=[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept^="image"])',
    });

    // The audio stage mounts no test_id on its drop zone (the only
    // marker there belongs to a conditional long-record panel, and the
    // file input itself is visually hidden), so the drop zone hosting
    // that input is the sanctioned css selector.
    await page.getByTestId("words-add-tabs-audio").click();
    const audioDropZone = page.locator(
      '[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept="audio/*"])',
    );
    await expect(audioDropZone).toBeVisible({ timeout: 10_000 });
    await sink.shot("words-add-audio", {
      marker:
        'css=[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept="audio/*"])',
    });

    // Back to the text tab, then the analyzed preview.
    await page.getByTestId("words-add-tabs-text").click();
    await expect(page.getByTestId("words-drawer-textarea")).toBeVisible({
      timeout: 10_000,
    });
    await page.getByTestId("words-drawer-textarea").fill("本");
    await page.getByTestId("words-drawer-analyze-btn").click();
    await expect(page.getByTestId("words-drawer-item").first()).toBeVisible({
      timeout: 30_000,
    });
    await sink.shot("words-add-preview", { marker: "words-drawer-item" });
  },
};
