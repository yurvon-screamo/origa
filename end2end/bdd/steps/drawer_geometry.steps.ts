import { expect, type Page } from "@playwright/test";
import { Then, When } from "../fixtures";
import {
  measureDrawer,
  type DrawerGeometry,
} from "../../helpers/drawer_geometry";

const DRAWER_IDS = ["kanji-add-drawer", "counters-add-drawer"] as const;
const TILE_SELECTOR =
  '[data-testid="kanji-drawer-item"], [data-testid="counters-drawer-item"]';
// The meaning span has no test-id; its class is the only stable marker.
const LABEL_SELECTOR = ".kanji-grid-tile-meaning, .counter-grid-tile-meaning";

When("открывается панель добавления", async ({ page }) => {
  await page.getByTestId("counters-add-btn").click();
  await expect(page.getByTestId("counters-add-drawer")).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.getByTestId("counters-drawer-item").first()).toBeVisible({
    timeout: 30_000,
  });
});

async function openDrawerGeometry(page: Page): Promise<DrawerGeometry> {
  for (const id of DRAWER_IDS) {
    const drawer = page.getByTestId(id);
    if (await drawer.isVisible().catch(() => false)) {
      return measureDrawer(page, id, TILE_SELECTOR, LABEL_SELECTOR, null);
    }
  }
  throw new Error("no add drawer is open");
}

Then("панель дровера и его плитки внутри вьюпорта", async ({ page }) => {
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
});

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
    const bad = labels.filter(
      (label) => label.text.endsWith("…") || (label.clipped && label.lines > 2),
    );
    expect(
      bad.map((label) => label.text),
      "подписи плиток обрезаны посреди слова",
    ).toEqual([]);
  },
);

Then(
  "подписи тайлов つ и 個 различны и не обрезаны посреди слова",
  async ({ page }) => {
    const labels = await page.evaluate(() => {
      const drawer = document.querySelector<HTMLElement>(
        '[data-testid="counters-add-drawer"]',
      );
      if (drawer === null) throw new Error("counters drawer is not open");
      const result: Record<string, string> = {};
      for (const tile of drawer.querySelectorAll<HTMLElement>(
        '[data-testid="counters-drawer-item"]',
      )) {
        const suffix = tile
          .querySelector(".counter-grid-tile-char")
          ?.textContent?.trim();
        const meaning = tile
          .querySelector(".counter-grid-tile-meaning")
          ?.textContent?.trim();
        if (suffix === "つ" || suffix === "個") {
          result[suffix] = meaning ?? "";
        }
      }
      return result;
    });

    expect(labels["つ"], "нет подписи つ").toBeTruthy();
    expect(labels["個"], "нет подписи 個").toBeTruthy();
    expect(labels["つ"]).not.toEqual(labels["個"]);
    for (const text of Object.values(labels)) {
      expect(text.endsWith("…"), `подпись обрезана: ${text}`).toBe(false);
    }
  },
);

Then("кнопка импорта отступает от нижней границы дровера", async ({ page }) => {
  const drawer = page.getByTestId("sets-import-drawer");
  await drawer.waitFor({ state: "visible", timeout: 15_000 });
  const { panel, frame, buttonBottom } = await measureDrawer(
    page,
    "sets-import-drawer",
    '[data-testid="sets-drawer-item"]',
    ".sets-drawer-word-text",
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
