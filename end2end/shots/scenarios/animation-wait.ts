import type { Locator } from "@playwright/test";

/**
 * Waits until the element's finite CSS transitions/animations settle.
 *
 * A drawer or modal is "visible" from its first mounted frame, while
 * the baseline must show the settled state. `toBeVisible` alone catches
 * the transition halfway through.
 */
export async function waitForAnimations(locator: Locator): Promise<void> {
  await locator.evaluate(async (element) => {
    const running = element
      .getAnimations({ subtree: true })
      .filter((animation) => animation.playState === "running");
    await Promise.all(
      running.map((animation) => animation.finished.catch(() => undefined)),
    );
  });
}
