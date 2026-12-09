import type { Page } from "@playwright/test";

/** The id on screen right now, without waiting: for a card already settled. */
export async function visibleNow(
  page: Page,
  testIds: readonly string[],
): Promise<string | null> {
  for (const id of testIds) {
    const visible = await page
      .getByTestId(id)
      .isVisible()
      .catch(() => false);
    if (visible) return id;
  }
  return null;
}

/** Clicks a control; a lost click is a miss, not a failed capture. */
export async function clickControl(page: Page, id: string): Promise<boolean> {
  try {
    await page.getByTestId(id).click({ timeout: 3_000 });
    return true;
  } catch {
    return false;
  }
}
