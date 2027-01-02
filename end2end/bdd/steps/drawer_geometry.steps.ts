import { expect } from "@playwright/test";
import { Then, When } from "../fixtures";
import {
  measureDrawer,
  type DrawerGeometry,
} from "../../helpers/drawer_geometry";
import { SetsPage } from "../../pages";

const DRAWER_IDS = ["kanji-add-drawer", "counters-add-drawer"] as const;
const TILE_SELECTOR =
  '[data-testid="kanji-drawer-item"], [data-testid="counters-drawer-item"]';
// The meaning span has no test-id; its class is the only stable marker.
const LABEL_SELECTOR = ".kanji-grid-tile-meaning, .counter-grid-tile-meaning";

async function openDrawerGeometry(
  page: import("@playwright/test").Page,
): Promise<DrawerGeometry> {
  for (const id of DRAWER_IDS) {
    const drawer = page.getByTestId(id);
    if (await drawer.isVisible().catch(() => false)) {
      return measureDrawer(page, id, TILE_SELECTOR, LABEL_SELECTOR, null);
    }
  }
  throw new Error("no add drawer is open");
}

Then(
  "панель дровера внутри вьюпорта, плитки не выходят за боковые границы",
  async ({ page }) => {
    const size = page.viewportSize();
    if (size === null) throw new Error("viewport is not set");
    const geometry = await openDrawerGeometry(page);
    const { panel } = geometry;

    expect(panel.left, "панель левее вьюпорта").toBeGreaterThanOrEqual(-1);
    expect(panel.top, "панель выше вьюпорта").toBeGreaterThanOrEqual(-1);
    expect(panel.right, "панель правее вьюпорта").toBeLessThanOrEqual(
      size.width + 1,
    );
    expect(panel.bottom, "панель ниже вьюпорта").toBeLessThanOrEqual(
      size.height + 1,
    );

    expect(geometry.tiles.length, "плитки не отрисованы").toBeGreaterThan(0);
    const outside = geometry.tiles.filter(
      (tile) => tile.left < panel.left - 1 || tile.right > panel.right + 1,
    );
    expect(outside, "плитки выходят за боковые границы панели").toEqual([]);
    const fullyInside = geometry.tiles.filter(
      (tile) => tile.top >= panel.top - 1 && tile.bottom <= panel.bottom + 1,
    );
    expect(
      fullyInside.length,
      "ни одна плитка целиком не помещается в панель",
    ).toBeGreaterThan(0);
  },
);

Then("у дровера нет рамки за пределами панели", async ({ page }) => {
  const size = page.viewportSize();
  if (size === null) throw new Error("viewport is not set");
  const { panel, frame } = await openDrawerGeometry(page);
  if (frame === null) return;

  expect(frame.left, "рамка левее панели").toBeGreaterThanOrEqual(
    panel.left - 1,
  );
  expect(frame.right, "рамка правее панели").toBeLessThanOrEqual(
    panel.right + 1,
  );
  expect(frame.top, "рамка выше панели").toBeGreaterThanOrEqual(panel.top - 1);
  expect(frame.bottom, "рамка ниже панели").toBeLessThanOrEqual(
    panel.bottom + 1,
  );
  expect(frame.right, "рамка правее вьюпорта").toBeLessThanOrEqual(
    size.width + 1,
  );
  expect(frame.bottom, "рамка ниже вьюпорта").toBeLessThanOrEqual(
    size.height + 1,
  );
});

Then(
  "подписи плиток дровера кандзи читаются целиком или в две строки",
  async ({ page }) => {
    const { labels } = await openDrawerGeometry(page);
    expect(labels.length, "подписи не отрисованы").toBeGreaterThan(0);
    // A horizontal overflow means the old nowrap/ellipsis rule is back;
    // more than two rendered lines means the clamp is gone.
    const bad = labels.filter(
      (label) => label.clipped || label.lines > 2 || label.text.endsWith("…"),
    );
    expect(
      bad.map((label) => ({
        text: label.text,
        clipped: label.clipped,
        lines: label.lines,
      })),
      "подписи плиток обрезаны",
    ).toEqual([]);
  },
);

When("выбирает ступень C1-1 в дровере суффиксов", async ({ page }) => {
  await page.getByTestId("counters-level-c1-1").click();
  await page
    .locator('[data-testid="counters-drawer-item"]')
    .first()
    .waitFor({ state: "visible", timeout: 10_000 });
});

Then("подписи тайлов つ и 個 различны и не обрезаны", async ({ page }) => {
  const labels = await page.evaluate(() => {
    const drawer = document.querySelector<HTMLElement>(
      '[data-testid="counters-add-drawer"]',
    );
    if (drawer === null) throw new Error("counters drawer is not open");
    const result: Record<
      string,
      { text: string; clipped: boolean; lines: number }
    > = {};
    for (const tile of drawer.querySelectorAll<HTMLElement>(
      '[data-testid="counters-drawer-item"]',
    )) {
      const suffix = tile
        .querySelector(".counter-grid-tile-char")
        ?.textContent?.trim();
      const meaning = tile.querySelector<HTMLElement>(
        ".counter-grid-tile-meaning",
      );
      if (meaning === null) continue;
      const lineHeight = Number.parseFloat(
        getComputedStyle(meaning).lineHeight,
      );
      if (suffix === "つ" || suffix === "個") {
        result[suffix] = {
          text: (meaning.textContent ?? "").trim(),
          clipped: meaning.scrollWidth > meaning.clientWidth + 3,
          lines: Number.isFinite(lineHeight)
            ? Math.round(meaning.getBoundingClientRect().height / lineHeight)
            : 1,
        };
      }
    }
    return result;
  });

  expect(labels["つ"], "нет подписи つ").toBeTruthy();
  expect(labels["個"], "нет подписи 個").toBeTruthy();
  expect(labels["つ"].text).not.toEqual(labels["個"].text);
  for (const [suffix, label] of Object.entries(labels)) {
    expect(label.clipped, `подпись ${suffix} обрезана горизонтально`).toBe(
      false,
    );
    expect(
      label.lines,
      `подпись ${suffix} занимает больше двух строк`,
    ).toBeLessThanOrEqual(2);
    expect(label.text.endsWith("…"), `подпись ${suffix} обрезана`).toBe(false);
  }
});

Then("кнопка импорта отступает от нижней границы дровера", async ({ page }) => {
  const setsPage = new SetsPage(page);
  await setsPage.drawer.waitFor({ state: "visible", timeout: 15_000 });
  const { panel, frame, buttonBottom } = await measureDrawer(
    page,
    "sets-import-drawer",
    "",
    "",
    "sets-drawer-import-btn",
  );
  expect(buttonBottom, "кнопка импорта не найдена").not.toBeNull();
  // The lowest *visible* border is the contract: the decorative frame
  // used to sit 8 px above the panel and touch the button exactly.
  const boundary = Math.min(panel.bottom, frame?.bottom ?? Infinity);
  const gap = boundary - (buttonBottom as number);
  expect(
    gap,
    `зазор кнопки до нижней рамки ${gap} px < 8 px`,
  ).toBeGreaterThanOrEqual(8);
});
