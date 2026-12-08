import type { Page } from "@playwright/test";

/** Optional live frame of a measured surface, driven by the harness env. */
export async function captureEvidence(page: Page, name: string): Promise<void> {
  const dir = process.env.ORIGA_TEXT_LABELS_SHOT_DIR;
  if (!dir) return;
  // Same contract as the shots harness: a frame is taken in a settled state,
  // not in the middle of an entrance animation.
  await page.screenshot({
    path: `${dir}/${name}.png`,
    fullPage: true,
    animations: "disabled",
  });
}
