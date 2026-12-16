import { expect, type Page } from "@playwright/test";

/**
 * The shared list empty block carries only the empty message: exactly
 * one `*-empty-state` container on the page and no links or buttons
 * inside it. Only the words page passes an empty-state CTA slot
 * (uwuwu#2648); every other list must stay text-only, so a CTA handed
 * to any of them (whatever its testid) fails here.
 */
export async function expectNoCtaInEmptyState(page: Page): Promise<void> {
  const container = page.locator('[data-testid$="-empty-state"]');
  await expect(container).toHaveCount(1);
  const interactive = await container
    .first()
    .evaluate((el) => el.querySelectorAll("a, button").length);
  expect(
    interactive,
    "empty-state block must not contain links or buttons",
  ).toBe(0);
}
