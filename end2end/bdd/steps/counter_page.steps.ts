import { expect } from "@playwright/test";
import { getAppBaseUrl } from "../../config";
import { When, Then } from "../fixtures";

const COUNTERS_URL = `${getAppBaseUrl()}/counters`;

When("пользователь открывает страницу счётчиков", async ({ page }) => {
  await page.goto(COUNTERS_URL);
  await page.getByTestId("counters-card").waitFor({ timeout: 30_000 });
});

Then("страница счётчиков показывает пустое состояние", async ({ page }) => {
  await expect(page.getByTestId("counters-empty-state")).toBeVisible({
    timeout: 15_000,
  });
});

When("пользователь открывает дровер добавления суффиксов", async ({ page }) => {
  await page.getByTestId("counters-add-btn").click();
  await page.getByTestId("counters-add-drawer").waitFor({ timeout: 15_000 });
  await page.getByTestId("counters-drawer-item").first().waitFor({
    state: "visible",
    timeout: 30_000,
  });
});

Then("в дровере доступны тайлы суффиксов", async ({ page }) => {
  const tiles = page.getByTestId("counters-drawer-item");
  const count = await tiles.count();
  expect(count, "N5 registry tiles must render").toBeGreaterThanOrEqual(10);
});

When(
  "пользователь выбирает тайл суффикса {string}",
  async ({ page }, suffix: string) => {
    await page
      .locator('[data-testid="counters-drawer-item"]', { hasText: suffix })
      .first()
      .click();
  },
);

When("пользователь подтверждает добавление из дровера", async ({ page }) => {
  await page.getByTestId("counters-drawer-add-btn").click();
  await page.getByTestId("counters-add-drawer").waitFor({
    state: "hidden",
    timeout: 30_000,
  });
});

Then(
  "в списке счётчиков появляется карточка суффикса {string}",
  async ({ page }, suffix: string) => {
    const card = page.locator('[data-testid="counter-card-item"]', {
      hasText: suffix,
    });
    await expect(card).toBeVisible({ timeout: 15_000 });
    await expect(card.getByTestId("counter-card-bindings")).toBeVisible();
  },
);

When(
  "пользователь открывает детальную карточку суффикса {string}",
  async ({ page }, suffix: string) => {
    await page
      .locator('[data-testid="counter-card-item"]', { hasText: suffix })
      .first()
      .click();
    await page.getByTestId("counters-detail-hero").waitFor({
      timeout: 15_000,
    });
  },
);

Then("в детальной карточке видна таблица чтений суффикса", async ({ page }) => {
  const table = page.getByTestId("counters-detail-table");
  await expect(table).toBeVisible({ timeout: 10_000 });
  const rows = table.getByTestId("counter-readings-row");
  // У 本 ровно 11 чтений: 1..=10 + 何. Шаг в этой фиче вызывается только с 本.
  expect(await rows.count(), "таблица чтений 本: ровно 11 строк").toBe(11);
});

Then("блок примеров — отдельная карточка верхнего уровня", async ({ page }) => {
  const examples = page.getByTestId("counters-detail-examples");
  await expect(examples).toBeVisible({ timeout: 15_000 });
  // Якорь паттерна «карточка в карточке» (задача 20261109231401):
  // примеры не потомок таблицы чтений — вложенная рамка не возвращается.
  const table = page.getByTestId("counters-detail-table");
  await expect(table.getByTestId("counters-detail-examples")).toHaveCount(0);
});

Then("breadcrumbs ведут назад к списку счётчиков", async ({ page }) => {
  const link = page.locator(".counter-breadcrumbs a");
  await expect(link).toBeVisible();
  await expect(link).toHaveAttribute("href", "/counters");
});

When("пользователь помечает суффикс известным из деталей", async ({ page }) => {
  await page.getByTestId("counters-detail-actions-mark-known-btn").click();
});

Then("все связки суффикса изучены в детальной карточке", async ({ page }) => {
  const summary = page.getByTestId("counters-detail-bindings");
  await expect(summary).toBeVisible({ timeout: 20_000 });
  await expect
    .poll(async () => summary.textContent(), { timeout: 30_000 })
    .toContain("11/11");
});

When(
  "пользователь добавляет суффикс в избранное из карточки",
  async ({ page }) => {
    await page.getByTestId("counter-card-item-favorite-btn").first().click();
  },
);

Then("карточка суффикса в избранном", async ({ page }) => {
  // Сердце меняет только SVG-fill — пользовательски значимый признак
  // избранного: карточка видна под статус-фильтром «Избранные».
  await page.getByTestId("counters-filter-favorite").click();
  await expect(page.getByTestId("counter-card-item").first()).toBeVisible({
    timeout: 15_000,
  });
});

When("пользователь открывает модалку удаления суффикса", async ({ page }) => {
  await page.getByTestId("counter-card-item-delete-btn").first().click();
  await page.getByTestId("counter-delete-modal").waitFor({
    state: "visible",
    timeout: 10_000,
  });
});

When("пользователь удаляет суффикс из карточки", async ({ page }) => {
  await page.getByTestId("counter-card-item-delete-btn").first().click();
  await page.getByTestId("counter-delete-modal").waitFor({
    state: "visible",
    timeout: 10_000,
  });
  await page.getByTestId("counter-delete-modal-confirm").click();
});

Then("страница счётчиков снова пуста", async ({ page }) => {
  await expect(page.getByTestId("counters-empty-state")).toBeVisible({
    timeout: 20_000,
  });
});

Then("карточка счётчика не уже 340px", async ({ page }) => {
  const card = page.getByTestId("counter-card-item").first();
  await expect(card).toBeVisible({ timeout: 15_000 });
  const box = await card.boundingBox();
  expect(box, "counter card must be rendered").not.toBeNull();
  expect(
    box!.width,
    "card width at desktop (uwuwu#2256)",
  ).toBeGreaterThanOrEqual(340);
});

Then("бейдж карточки счётчика в одну строку", async ({ page }) => {
  const tag = page.locator('[data-testid^="counter-card-status-"]').first();
  await expect(tag).toBeVisible({ timeout: 15_000 });
  const lines = await tag.evaluate((el) => el.getClientRects().length);
  expect(lines, "status badge must not wrap (uwuwu#2256)").toBe(1);
});

Then("описание карточки счётчика не больше двух строк", async ({ page }) => {
  const answer = page.locator('[data-testid^="counter-card-answer-"]').first();
  await expect(answer).toBeVisible({ timeout: 15_000 });
  const lines = await answer.evaluate((el) => {
    const range = document.createRange();
    range.selectNodeContents(el);
    return Array.from(range.getClientRects()).filter((rect) => rect.height > 0)
      .length;
  });
  expect(
    lines,
    "gloss must fit in at most two lines (uwuwu#2256)",
  ).toBeLessThanOrEqual(2);
});
