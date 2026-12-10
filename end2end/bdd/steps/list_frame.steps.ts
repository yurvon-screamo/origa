import { expect, type Locator, type Page } from "@playwright/test";

import { contrastRatio } from "../../helpers/contrast";
import { Then, When } from "../fixtures";

// Design tokens from origa_ui/input.css :root.
const PAPER = "rgb(253, 251, 247)";
const BLACK = "rgb(26, 25, 21)";

async function firstCard(page: Page, testId: string): Promise<Locator> {
  const card = page.getByTestId(testId).first();
  await expect(card).toBeVisible({ timeout: 30_000 });
  return card;
}

function cardInk(card: Locator) {
  return card.evaluate((el) => {
    const label = el.querySelector(".fsrs-label");
    const bar = el.querySelector(".fsrs-bar");
    if (!label || !bar) throw new Error("card has no FSRS metrics");
    return {
      background: getComputedStyle(el).backgroundColor,
      label: getComputedStyle(label).color,
      track: getComputedStyle(bar).backgroundColor,
    };
  });
}

When(
  "пользователь наводит курсор на первую карточку грамматики",
  async ({ page }) => {
    const card = await firstCard(page, "grammar-card-item");
    await card.hover();
    await page.waitForTimeout(250);
  },
);

When(
  "пользователь наводит курсор на первую карточку кандзи",
  async ({ page }) => {
    const card = await firstCard(page, "kanji-card-item");
    await card.hover();
    await page.waitForTimeout(250);
  },
);

When(
  "пользователь наводит курсор на первую карточку счётчика",
  async ({ page }) => {
    const card = await firstCard(page, "counter-card-item");
    await card.hover();
    await page.waitForTimeout(250);
  },
);

Then("фон карточки грамматики остаётся бумажным", async ({ page }) => {
  const card = await firstCard(page, "grammar-card-item");
  expect(
    await card.evaluate((el) => getComputedStyle(el).backgroundColor),
  ).toBe(PAPER);
});

Then(
  "полоса правила не выходит за левую границу карточки грамматики",
  async ({ page }) => {
    const card = await firstCard(page, "grammar-card-item");
    const geometry = await card.evaluate((el) => {
      const rule = el.querySelector(".grammar-card-rule-box");
      if (!rule) throw new Error("card has no rule box");
      return {
        cardLeft: el.getBoundingClientRect().left,
        ruleLeft: rule.getBoundingClientRect().left,
        afterZ: getComputedStyle(el, "::after").zIndex,
        transform: getComputedStyle(el).transform,
      };
    });
    expect(geometry.ruleLeft).toBeGreaterThanOrEqual(geometry.cardLeft);
    expect(geometry.afterZ).toBe("-1");
    expect(
      geometry.transform,
      "hover must not turn the card into a stacking context over its shadow",
    ).toBe("none");
  },
);

async function expectReadableScales(card: Locator): Promise<void> {
  const ink = await cardInk(card);
  expect(
    contrastRatio(ink.label, ink.background),
    "FSRS label must stay readable against the card background",
  ).toBeGreaterThanOrEqual(4.5);
  expect(
    ink.track,
    "an empty FSRS bar must remain distinct from the card background",
  ).not.toBe(ink.background);
}

Then("метки шкал карточки грамматики контрастны фону", async ({ page }) => {
  await expectReadableScales(await firstCard(page, "grammar-card-item"));
});

Then("метки шкал карточки кандзи контрастны фону", async ({ page }) => {
  await expectReadableScales(await firstCard(page, "kanji-card-item"));
});

Then("метки шкал карточки счётчика контрастны фону", async ({ page }) => {
  await expectReadableScales(await firstCard(page, "counter-card-item"));
});

async function expectInnerBoxInside(
  card: Locator,
  innerSelector: string,
): Promise<void> {
  const state = await card.evaluate((el, selector) => {
    const inner = el.querySelector(selector);
    if (!inner) throw new Error(`card has no inner box: ${selector}`);
    const cardRect = el.getBoundingClientRect();
    const innerRect = inner.getBoundingClientRect();
    return {
      cardBg: getComputedStyle(el).backgroundColor,
      innerBg: getComputedStyle(inner).backgroundColor,
      transform: getComputedStyle(el).transform,
      leftGap: innerRect.left - cardRect.left,
      rightGap: cardRect.right - innerRect.right,
    };
  }, innerSelector);
  expect(
    state.cardBg,
    "the card body must not be overwritten by its shadow",
  ).toBe(PAPER);
  expect(
    state.innerBg,
    "the inner box must not be overwritten by its shadow",
  ).toBe(PAPER);
  expect(
    state.transform,
    "hover must not turn the card into a stacking context over its shadow",
  ).toBe("none");
  expect(state.leftGap).toBeGreaterThanOrEqual(0);
  expect(state.rightGap).toBeGreaterThanOrEqual(0);
}

Then("фон карточки кандзи остаётся бумажным", async ({ page }) => {
  const card = await firstCard(page, "kanji-card-item");
  expect(
    await card.evaluate((el) => getComputedStyle(el).backgroundColor),
  ).toBe(PAPER);
});

Then(
  "внутренняя карточка кандзи не выходит за внешнюю рамку",
  async ({ page }) => {
    await expectInnerBoxInside(
      await firstCard(page, "kanji-card-item"),
      ".kanji-card-kanji-box",
    );
  },
);

Then("фон карточки счётчика остаётся бумажным", async ({ page }) => {
  const card = await firstCard(page, "counter-card-item");
  expect(
    await card.evaluate((el) => getComputedStyle(el).backgroundColor),
  ).toBe(PAPER);
});

Then(
  "внутренняя карточка счётчика не выходит за внешнюю рамку",
  async ({ page }) => {
    await expectInnerBoxInside(
      await firstCard(page, "counter-card-item"),
      ".counter-card-char-box",
    );
  },
);

When(
  "пользователь выбирает уровень N5 в фильтрах наборов",
  async ({ page }) => {
    await page.getByTestId("sets-level-n5").click();
  },
);

Then(
  "в каждом ряду фильтров наборов ровно один активный чип",
  async ({ page }) => {
    for (const id of [
      "sets-level-filters",
      "sets-type-filters",
      "sets-import-filters",
    ]) {
      await expect(page.getByTestId(id).locator(".tag-filled")).toHaveCount(1);
    }
  },
);

Then("активный чип наборов остаётся чёрным под курсором", async ({ page }) => {
  const chip = page.getByTestId("sets-level-n5");
  const style = await chip.evaluate((el) => ({
    background: getComputedStyle(el).backgroundColor,
    innerBorder: getComputedStyle(el, "::before").opacity,
  }));
  expect(
    style.background,
    "an active chip must keep its black fill on hover",
  ).toBe(BLACK);
  expect(Number(style.innerBorder)).toBe(0);
});

When("пользователь наводит курсор на неактивный чип N4", async ({ page }) => {
  await page.getByTestId("sets-level-n4").hover();
  await page.waitForTimeout(250);
});

Then(
  "шапка фильтров наборов занимает меньше половины экрана",
  async ({ page }) => {
    const viewport = page.viewportSize();
    if (!viewport) throw new Error("viewport is not set");
    const header = page.locator('[data-testid="sets-page"] .space-y-4').first();
    await expect(header).toBeVisible({ timeout: 30_000 });
    const box = await header.boundingBox();
    if (!box) throw new Error("filter header has no box");
    expect(
      box.height,
      "search and filters must leave half the screen to cards",
    ).toBeLessThan(viewport.height * 0.5);
  },
);

Then("на экране видно больше одной карточки набора", async ({ page }) => {
  const viewport = page.viewportSize();
  if (!viewport) throw new Error("viewport is not set");
  const cards = page.getByTestId("sets-card-item");
  await expect(cards.nth(1)).toBeVisible({ timeout: 30_000 });
  const second = await cards.nth(1).boundingBox();
  if (!second) throw new Error("the second card has no box");
  expect(
    second.y,
    "a second card must fit above the bottom tab bar",
  ).toBeLessThan(viewport.height - 92);
});
