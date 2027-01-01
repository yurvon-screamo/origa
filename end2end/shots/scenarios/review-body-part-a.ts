// Part of `review-body.ts`, extracted without behavior change (uwuwu#3493).
import { type Locator, type Page } from "@playwright/test";

export async function clickFirstVisible(
  page: Page,
  testIds: readonly string[],
  timeout = 1_500,
): Promise<string | null> {
  for (const id of testIds) {
    const locator = page.getByTestId(id);
    // isVisible() returns immediately (ignores timeouts) — a mounting
    // card would read as absent. waitFor actually waits.
    const visible = await locator
      .waitFor({ state: "visible", timeout })
      .then(() => true)
      .catch(() => false);
    if (visible) {
      // WASM can re-render the card between the visibility probe and
      // the click. A lost click is a miss, not a failed capture — the
      // caller moves on to the next control.
      try {
        await locator.click({ timeout: 3_000 });
        return id;
      } catch {
        continue;
      }
    }
  }
  return null;
}

export async function isVisible(
  locator: Locator,
  timeout: number,
): Promise<boolean> {
  try {
    await locator.waitFor({ state: "visible", timeout });
    return true;
  } catch {
    return false;
  }
}

export async function waitForKanjiDiagram(page: Page): Promise<void> {
  if (typeof page.waitForFunction !== "function") return;
  try {
    await page.waitForFunction(
      () => {
        const container = document.querySelector(".kanji-animation-svg");
        return (
          container === null ||
          container.querySelector("svg") !== null ||
          container.querySelector(".kanji-fallback") !== null
        );
      },
      undefined,
      { timeout: 10_000 },
    );
    return;
  } catch {
    // Bounded wait exhausted: re-check the live state below. The
    // unit-test fake page has no evaluate — there the walk stays
    // best-effort, as before.
  }
  if (typeof page.evaluate !== "function") return;
  const state: string = await page.evaluate(() => {
    const container = document.querySelector(".kanji-animation-svg");
    if (container === null) return "absent";
    if (container.querySelector("svg") !== null) return "svg";
    if (container.querySelector(".kanji-fallback") !== null) return "fallback";
    return "empty";
  });
  if (state === "empty") {
    throw new Error(
      "kanji diagram container present but neither svg nor fallback settled within 10s — refusing to frame the empty slot (uwuwu#2250)",
    );
  }
}
