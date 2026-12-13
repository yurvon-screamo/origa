import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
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
/**
 * Drawer-scoped drop zones hosting the file inputs. The inputs
 * themselves are visually hidden and the native picker buttons render
 * desktop-Tauri only, so the drop zone is the sanctioned selector — one
 * constant feeds both the assert and the marker, they cannot drift apart.
 */
const IMAGE_DROP_ZONE =
  '[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept^="image"])';
const AUDIO_DROP_ZONE =
  '[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept="audio/*"])';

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

    // The Anki tab content carries its own root marker.
    await page.getByTestId("words-add-tabs-anki").click();
    await expect(page.getByTestId("words-drawer-anki")).toBeVisible({
      timeout: 10_000,
    });
    await sink.shot("words-add-anki", { marker: "words-drawer-anki" });

    // The image tab: the native picker button renders desktop-Tauri
    // only (native_file_button.rs), so in the browser build the frame
    // settles on the drop zone hosting the image file input.
    await page.getByTestId("words-add-tabs-image").click();
    await expect(page.locator(IMAGE_DROP_ZONE)).toBeVisible({
      timeout: 10_000,
    });
    await sink.shot("words-add-image", { marker: `css=${IMAGE_DROP_ZONE}` });

    // The audio stage mounts no test_id on its drop zone (the only
    // marker there belongs to a conditional long-record panel), so the
    // frame settles on the drop zone hosting the audio file input.
    await page.getByTestId("words-add-tabs-audio").click();
    await expect(page.locator(AUDIO_DROP_ZONE)).toBeVisible({
      timeout: 10_000,
    });
    await sink.shot("words-add-audio", { marker: `css=${AUDIO_DROP_ZONE}` });

    // Back to the text tab, then the analyzed preview.
    await page.getByTestId("words-add-tabs-text").click();
    await expect(page.getByTestId("words-drawer-textarea")).toBeVisible({
      timeout: 10_000,
    });
    // A base + い-form pair in one input (uwuwu#1865): the family is
    // counted once and the base row is marked as a selection duplicate.
    // 本 joins the input (uwuwu#2423): its preview row must carry the
    // first-meaning reading ホン, not the dictionary-first モト.
    // 中 joins the input (uwuwu#2450): its preview row must carry the
    // proven reading チュウ, not the dictionary-first ナカ.
    await page.getByTestId("words-drawer-textarea").fill("青 青い 本 中");
    await page.getByTestId("words-drawer-analyze-btn").click();
    await expect(page.getByTestId("analyzed-duplicate-badge")).toBeVisible({
      timeout: 30_000,
    });
    // The fourth row （中） pushes the action buttons below the fold at
    // 800px (uwuwu#2450 review Low); scroll every scrollable descendant
    // of the drawer to the bottom so the pinned row and the buttons
    // share the frame.
    await page.getByTestId("words-add-drawer").evaluate((el) => {
      const targets = [el, ...el.querySelectorAll("*")];
      for (const t of targets) {
        if (t.scrollHeight > t.clientHeight) t.scrollTop = t.scrollHeight;
      }
    });
    await sink.shot("words-add-preview", { marker: "words-drawer-preview" });
  },
};
