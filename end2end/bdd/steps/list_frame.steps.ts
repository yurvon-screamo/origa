import { expect, type Locator, type Page } from "@playwright/test";

import { contrastRatio } from "../../helpers/contrast";
import { Then, When } from "../fixtures";

async function tokenRgb(page: Page, token: string): Promise<string> {
  const raw = await page.evaluate(
    (name) =>
      getComputedStyle(document.documentElement).getPropertyValue(name).trim(),
    token,
  );
  const match = raw.match(/^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i);
  if (!match) throw new Error(`token ${token} is not a hex color: ${raw}`);
  return `rgb(${parseInt(match[1], 16)}, ${parseInt(match[2], 16)}, ${parseInt(match[3], 16)})`;
}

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

async function hoverCard(page: Page, testId: string): Promise<void> {
  const card = await firstCard(page, testId);
  await card.hover();
  await expect(card).toHaveCSS("transform", "none");
}

When(
  "пользователь наводит курсор на первую карточку грамматики",
  async ({ page }) => {
    await hoverCard(page, "grammar-card-item");
  },
);

When(
  "пользователь наводит курсор на первую карточку кандзи",
  async ({ page }) => {
    await hoverCard(page, "kanji-card-item");
  },
);

When(
  "пользователь наводит курсор на первую карточку счётчика",
  async ({ page }) => {
    await hoverCard(page, "counter-card-item");
  },
);

When(
  "пользователь наводит курсор на первую карточку слова",
  async ({ page }) => {
    await hoverCard(page, "words-card-item");
  },
);

Then("фон карточки грамматики остаётся бумажным", async ({ page }) => {
  const card = await firstCard(page, "grammar-card-item");
  await expect(card).toHaveCSS(
    "background-color",
    await tokenRgb(page, "--bg-paper"),
  );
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
        transition: getComputedStyle(el).transitionProperty,
      };
    });
    expect(geometry.ruleLeft).toBeGreaterThanOrEqual(geometry.cardLeft);
    expect(geometry.afterZ).toBe("-1");
    expect(geometry.transition).toContain("top");
  },
);

async function expectReadableScales(card: Locator): Promise<void> {
  await expect
    .poll(
      async () => {
        const ink = await cardInk(card);
        return contrastRatio(ink.label, ink.background);
      },
      { message: "FSRS label must stay readable against the card background" },
    )
    .toBeGreaterThanOrEqual(4.5);
  await expect
    .poll(async () => {
      const ink = await cardInk(card);
      return ink.track !== ink.background;
    })
    .toBe(true);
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
  page: Page,
  card: Locator,
  innerSelector: string,
): Promise<void> {
  const paper = await tokenRgb(page, "--bg-paper");
  const state = await card.evaluate((el, selector) => {
    const inner = el.querySelector(selector);
    if (!inner) throw new Error(`card has no inner box: ${selector}`);
    const cardRect = el.getBoundingClientRect();
    const innerRect = inner.getBoundingClientRect();
    return {
      cardBg: getComputedStyle(el).backgroundColor,
      innerBg: getComputedStyle(inner).backgroundColor,
      transform: getComputedStyle(el).transform,
      transition: getComputedStyle(el).transitionProperty,
      leftGap: innerRect.left - cardRect.left,
      rightGap: cardRect.right - innerRect.right,
    };
  }, innerSelector);
  expect(
    state.cardBg,
    "the card body must not be overwritten by its shadow",
  ).toBe(paper);
  expect(
    state.innerBg,
    "the inner box must not be overwritten by its shadow",
  ).toBe(paper);
  expect(state.transform).toBe("none");
  expect(state.transition).toContain("top");
  expect(state.leftGap).toBeGreaterThanOrEqual(0);
  expect(state.rightGap).toBeGreaterThanOrEqual(0);
}

Then("фон карточки кандзи остаётся бумажным", async ({ page }) => {
  const card = await firstCard(page, "kanji-card-item");
  await expect(card).toHaveCSS(
    "background-color",
    await tokenRgb(page, "--bg-paper"),
  );
});

Then(
  "внутренняя карточка кандзи не выходит за внешнюю рамку",
  async ({ page }) => {
    await expectInnerBoxInside(
      page,
      await firstCard(page, "kanji-card-item"),
      ".kanji-card-kanji-box",
    );
  },
);

Then("фон карточки счётчика остаётся бумажным", async ({ page }) => {
  const card = await firstCard(page, "counter-card-item");
  await expect(card).toHaveCSS(
    "background-color",
    await tokenRgb(page, "--bg-paper"),
  );
});

Then(
  "внутренняя карточка счётчика не выходит за внешнюю рамку",
  async ({ page }) => {
    await expectInnerBoxInside(
      page,
      await firstCard(page, "counter-card-item"),
      ".counter-card-char-box",
    );
  },
);

Then("фон карточки слова остаётся бумажным", async ({ page }) => {
  const card = await firstCard(page, "words-card-item");
  await expect(card).toHaveCSS(
    "background-color",
    await tokenRgb(page, "--bg-paper"),
  );
  await expect(card).toHaveCSS("transform", "none");
});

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
  await expect(chip).toHaveCSS(
    "background-color",
    await tokenRgb(page, "--fg-black"),
  );
  await expect
    .poll(() => chip.evaluate((el) => getComputedStyle(el, "::before").opacity))
    .toBe("0");
});

When("пользователь наводит курсор на неактивный чип N4", async ({ page }) => {
  await page.getByTestId("sets-level-n4").hover();
});

Then(
  "шапка фильтров наборов занимает меньше половины экрана",
  async ({ page }) => {
    const viewport = page.viewportSize();
    if (!viewport) throw new Error("viewport is not set");
    const header = page.getByTestId("sets-filters-header");
    await expect(header).toBeVisible({ timeout: 30_000 });
    const box = await header.boundingBox();
    if (!box) throw new Error("filter header has no box");
    expect(
      box.height,
      "search and filters must leave half the screen to cards",
    ).toBeLessThan(viewport.height * 0.5);
  },
);

Then("каждый ряд фильтров наборов занимает одну строку", async ({ page }) => {
  for (const id of [
    "sets-level-filters",
    "sets-type-filters",
    "sets-import-filters",
  ]) {
    const row = page.getByTestId(id);
    await expect(row).toHaveCSS("flex-wrap", "nowrap");
    await expect(row).toHaveCSS("gap", "6px");
    const box = await row.boundingBox();
    if (!box) throw new Error(`${id} has no box`);
    expect(box.height, `${id} must stay on one line`).toBeLessThan(40);
  }
});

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
