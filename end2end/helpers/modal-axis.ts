import { expect, type Page } from "@playwright/test";

interface Geometry {
  readonly delta: number | null;
  readonly actions: ReadonlyArray<{ width: number; height: number }>;
  readonly boxWidth: number;
  readonly docScrollWidth: number;
  readonly docClientWidth: number;
}

/**
 * Modal header axis and mobile action zones (uwuwu#1875).
 *
 * The title's first line — not its whole box — is the reference: onboarding
 * and drawer titles wrap at 390 px, so the centre of the h3 would put the X
 * between the lines. The range's first client rect is that first line.
 * The h3 has no data-testid marker; the class is the only handle, as in
 * feedback.page.ts's header-axis probe.
 */
async function probe(
  page: Page,
  testId: string,
  actionSelector?: string,
): Promise<Geometry | null> {
  // The modal enters with a scale animation; measuring mid-flight would
  // shrink both the box and its buttons by the same factor.
  await page.locator(`[data-testid="${testId}"]`).evaluate(async (element) => {
    const animations =
      typeof element.getAnimations === "function"
        ? element.getAnimations({ subtree: true })
        : [];
    await Promise.all(
      animations
        .filter((animation) => animation.playState === "running")
        .map((animation) => animation.finished.catch(() => undefined)),
    );
  });

  return page.evaluate(
    ({ testId, actionSelector }) => {
      const box = document.querySelector(`[data-testid="${testId}"]`);
      const title = box?.querySelector("h3.drawer-header");
      const close = document.querySelector(`[data-testid="${testId}-close"]`);
      if (!box || !title || !close || !title.firstChild) return null;

      const range = document.createRange();
      range.selectNodeContents(title.firstChild);
      const firstLine = Array.from(range.getClientRects())[0];
      if (!firstLine) return null;

      const closeRect = close.getBoundingClientRect();
      const closeY = closeRect.y + closeRect.height / 2;
      const actions = actionSelector
        ? Array.from(box.querySelectorAll(actionSelector)).map((element) => {
            const rect = element.getBoundingClientRect();
            return { width: rect.width, height: rect.height };
          })
        : [];
      const boxRect = box.getBoundingClientRect();
      const boxStyle = window.getComputedStyle(box);
      const contentWidth =
        boxRect.width -
        parseFloat(boxStyle.paddingLeft) -
        parseFloat(boxStyle.paddingRight);

      return {
        delta: Math.abs(closeY - (firstLine.y + firstLine.height / 2)),
        actions,
        boxWidth: contentWidth,
        docScrollWidth: document.documentElement.scrollWidth,
        docClientWidth: document.documentElement.clientWidth,
      };
    },
    { testId, actionSelector },
  );
}

export async function expectHeaderAxis(
  page: Page,
  testId: string,
): Promise<void> {
  await expect(async () => {
    const geometry = await probe(page, testId);
    expect(geometry, `${testId} header is rendered`).not.toBeNull();
    expect(
      geometry!.delta,
      `${testId} axis probe found both nodes`,
    ).not.toBeNull();
    expect(
      geometry!.delta as number,
      `${testId}: close sits on the first title line`,
    ).toBeLessThanOrEqual(4);
  }).toPass({ timeout: 10_000 });
}

export async function expectActionsHalfWidth(
  page: Page,
  testId: string,
  actionSelector: string,
): Promise<void> {
  await expect(async () => {
    const geometry = await probe(page, testId, actionSelector);
    expect(geometry, `${testId} header is rendered`).not.toBeNull();
    expect(geometry!.actions, `${testId} has two action buttons`).toHaveLength(
      2,
    );
    for (const action of geometry!.actions) {
      expect(
        action.width,
        `${testId}: each action takes about half the modal width`,
      ).toBeGreaterThanOrEqual(geometry!.boxWidth / 2 - 12);
      expect(
        action.height,
        `${testId}: each action is thumb-sized`,
      ).toBeGreaterThanOrEqual(44);
    }
    expect(
      geometry!.docScrollWidth,
      `${testId}: no horizontal scroll at 390 px`,
    ).toBeLessThanOrEqual(geometry!.docClientWidth);
  }).toPass({ timeout: 10_000 });
}
