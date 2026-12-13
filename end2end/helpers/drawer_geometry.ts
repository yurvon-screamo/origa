import type { Page } from "@playwright/test";

export interface DrawerGeometry {
  panel: { left: number; right: number; top: number; bottom: number };
  frame: { left: number; right: number; top: number; bottom: number } | null;
  tiles: { left: number; right: number; top: number; bottom: number }[];
  labels: { text: string; clipped: boolean; lines: number }[];
  buttonBottom: number | null;
}

/**
 * Each probe is self-contained: page.evaluate serializes its callback into
 * the browser, so a module-scope closure would not exist there (tsc and
 * ESLint stay silent about that failure). Probes are separate functions so
 * none crosses the repository's complexity smell threshold.
 */
async function probeSurface(page: Page, drawerTestId: string) {
  return page.evaluate(async (id: string) => {
    const drawer = document.querySelector<HTMLElement>(`[data-testid="${id}"]`);
    if (drawer === null) throw new Error(`no drawer ${id}`);
    // The slide-in is a 0.3 s transform: measuring during it reports the
    // pre-animation box, not the layout under test.
    await Promise.all(
      drawer
        .getAnimations()
        .map((animation) => animation.finished.catch(() => undefined)),
    );
    const box = drawer.getBoundingClientRect();
    const after = getComputedStyle(drawer, "::after");
    let frame = null;
    if (after.content !== "none" && after.content !== "normal") {
      // Offsets resolve against the padding box, not the border box.
      const originX = box.left + drawer.clientLeft;
      const originY = box.top + drawer.clientTop;
      const left = Number.parseFloat(after.left);
      const top = Number.parseFloat(after.top);
      const right = Number.parseFloat(after.right);
      const bottom = Number.parseFloat(after.bottom);
      const width = Number.parseFloat(after.width) || 0;
      const height = Number.parseFloat(after.height) || 0;
      const x = Number.isFinite(left)
        ? originX + left
        : originX + drawer.clientWidth - right - width;
      const y = Number.isFinite(top)
        ? originY + top
        : originY + drawer.clientHeight - bottom - height;
      frame = { left: x, right: x + width, top: y, bottom: y + height };
    }
    return {
      panel: {
        left: box.left,
        right: box.right,
        top: box.top,
        bottom: box.bottom,
      },
      frame,
    };
  }, drawerTestId);
}

async function probeContent(
  page: Page,
  drawerTestId: string,
  tileSelector: string,
  labelSelector: string,
) {
  return page.evaluate(
    ({ id, tileSelector, labelSelector }) => {
      const drawer = document.querySelector<HTMLElement>(
        `[data-testid="${id}"]`,
      );
      if (drawer === null) throw new Error(`no drawer ${id}`);
      const tileElements =
        tileSelector === ""
          ? []
          : [...drawer.querySelectorAll<HTMLElement>(tileSelector)];
      const tiles = tileElements.map((tile) => {
        const box = tile.getBoundingClientRect();
        return {
          left: box.left,
          right: box.right,
          top: box.top,
          bottom: box.bottom,
        };
      });
      const labelElements =
        labelSelector === ""
          ? []
          : [...drawer.querySelectorAll<HTMLElement>(labelSelector)];
      const labels = labelElements.map((label) => {
        const lineHeight = Number.parseFloat(
          getComputedStyle(label).lineHeight,
        );
        return {
          text: (label.textContent ?? "").trim(),
          // Uppercase letter-spacing leaves ~2 px of trailing width even on
          // a fully rendered label; the old nowrap/ellipsis overflow is much
          // larger (hundreds of px), so a 3 px tolerance still catches it.
          clipped: label.scrollWidth > label.clientWidth + 3,
          lines: Number.isFinite(lineHeight)
            ? Math.round(label.getBoundingClientRect().height / lineHeight)
            : 1,
        };
      });
      return { tiles, labels };
    },
    { id: drawerTestId, tileSelector, labelSelector },
  );
}

async function probeButton(
  page: Page,
  drawerTestId: string,
  buttonTestId: string,
) {
  return page.evaluate(
    (ids: { drawer: string; button: string }) => {
      const drawer = document.querySelector<HTMLElement>(
        `[data-testid="${ids.drawer}"]`,
      );
      const button = drawer?.querySelector<HTMLElement>(
        `[data-testid="${ids.button}"]`,
      );
      return button === undefined || button === null
        ? null
        : button.getBoundingClientRect().bottom;
    },
    { drawer: drawerTestId, button: buttonTestId },
  );
}

/** Geometry of a real drawer as rendered. The meaning span and tiles have
 * no data-testid, so their classes are the only stable markers. */
export async function measureDrawer(
  page: Page,
  drawerTestId: string,
  tileSelector: string,
  labelSelector: string,
  buttonTestId: string | null,
): Promise<DrawerGeometry> {
  // Surface first: it waits out the slide-in transform, so the tile and
  // button probes measure the settled layout.
  const surface = await probeSurface(page, drawerTestId);
  const [content, buttonBottom] = await Promise.all([
    probeContent(page, drawerTestId, tileSelector, labelSelector),
    buttonTestId === null
      ? Promise.resolve(null)
      : probeButton(page, drawerTestId, buttonTestId),
  ]);
  return { ...surface, ...content, buttonBottom };
}
