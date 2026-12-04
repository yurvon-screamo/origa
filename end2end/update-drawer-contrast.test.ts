import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import { chromium, type Browser, type Page } from "@playwright/test";

/**
 * The update drawer sits on an opaque cream veil. Its own surface must
 * stay a different color, otherwise the dialog reads as a sheet of the
 * backdrop with only its hairline border to reveal it.
 *
 * The probe reads computed styles from the real stylesheet, not from a
 * copy of the declarations: a future rename of the surface token that
 * collides with the veil again is caught here. Unknown `@tailwind`
 * at-rules are ignored by the browser, so the raw input.css can be used
 * directly and no WASM bundle build is needed.
 */
const stylesheet = readFileSync(
  fileURLToPath(new URL("../origa_ui/input.css", import.meta.url)),
  "utf8",
);

async function readSurfaceColors(page: Page): Promise<{
  backdrop: string;
  content: string;
}> {
  await page.setContent(`<style>${stylesheet}</style>
    <div class="update-drawer-backdrop">
      <div class="card update-drawer-content"></div>
    </div>`);
  return {
    backdrop: await page
      .locator(".update-drawer-backdrop")
      .evaluate((element) => getComputedStyle(element).backgroundColor),
    content: await page
      .locator(".update-drawer-content")
      .evaluate((element) => getComputedStyle(element).backgroundColor),
  };
}

describe("update drawer surface on the opaque backdrop", () => {
  let browser: Browser;

  before(async () => {
    browser = await chromium.launch({
      args: ["--disable-dev-shm-usage"],
    });
  });

  after(async () => {
    await browser.close();
  });

  it("keeps the drawer surface distinct from the veil color", async () => {
    const page = await browser.newPage();
    try {
      const { backdrop, content } = await readSurfaceColors(page);
      assert.match(backdrop, /^rgb\(/);
      assert.match(content, /^rgb\(/);
      assert.notEqual(
        content,
        backdrop,
        `drawer surface ${content} must differ from backdrop ${backdrop}`,
      );
    } finally {
      await page.close();
    }
  });
});
