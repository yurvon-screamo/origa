import { expect, type Page } from "@playwright/test";

import { When, Then } from "../fixtures";

const EDGE_TOLERANCE = 2;
const ELLIPSIS_TOLERANCE = 1;
const MIN_PAGE_PADDING = 16;
const DEVICE_INSET = 48;

/**
 * Mobile shell regressions (uwuwu#1936): page width and the two-row detail
 * header, the onboarding action bar and tab label, and the counter pack
 * table wrapper. Most assertions read layout rects and stay red until the
 * CSS actually fits; the scoring-bar guard also reads computed style to
 * prove the empty container carries no bar decoration.
 */

async function viewport(page: Page) {
  const size = page.viewportSize();
  if (!size) throw new Error("viewport is not set");
  return size;
}

async function rect(page: Page, testId: string) {
  const box = await page.getByTestId(testId).boundingBox();
  expect(box, `${testId} must be rendered`).not.toBeNull();
  return box!;
}

When(
  "пользователь устанавливает десктопный размер 1280×800",
  async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
  },
);

When("пользователь устанавливает размер 1023×768", async ({ page }) => {
  await page.setViewportSize({ width: 1023, height: 768 });
});

When("пользователь устанавливает размер 1024×600", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 600 });
});

When("пользователь устанавливает размер 1920×1080", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 });
});

When("пользователь открывает шаг темпа онбординга", async ({ page }) => {
  await expect(page.getByTestId("onboarding-intro-step")).toBeVisible({
    timeout: 60_000,
  });
  await page.getByTestId("onboarding-next").click();
  await expect(page.getByTestId("onboarding-load-step")).toBeVisible({
    timeout: 15_000,
  });
});

When(
  "пользователь выбирает все приложения и открывает шаг прогресса",
  async ({ page }) => {
    await expect(page.getByTestId("onboarding-apps-step")).toBeVisible({
      timeout: 15_000,
    });
    // Click by stable app id: the list re-renders on each toggle, so index
    // based iteration would hit different rows after the first click.
    for (const id of [
      "Anki",
      "Migii",
      "DuolingoRu",
      "DuolingoEn",
      "Irodori",
      "MinnaNoNihongo",
    ]) {
      const card = page.getByTestId(`apps-step-app-${id}`);
      if (await card.count()) await card.click();
    }
    await page.getByTestId("onboarding-next").click();
    const progress = page.getByTestId("onboarding-progress-step");
    await expect(progress).toBeVisible({ timeout: 15_000 });
  },
);

Then("шаг прогресса показывает выбранные приложения", async ({ page }) => {
  await expect(page.getByTestId("onboarding-progress-step")).not.toContainText(
    "Вы не выбрали ни одно приложение",
  );
});

When("таблица чтений пачки раскрыта", async ({ page }) => {
  await expect(page.getByTestId("counter-bindings-card")).toBeVisible({
    timeout: 30_000,
  });
  if (
    await page
      .getByTestId("counter-binding-front")
      .isVisible()
      .catch(() => false)
  ) {
    await page.keyboard.press(" ");
    await expect(page.getByTestId("counter-binding-answer")).toBeVisible({
      timeout: 10_000,
    });
  }
  await page.getByTestId("counter-binding-mutations-toggle").click();
  await expect(page.getByTestId("counter-binding-mutations")).toBeVisible({
    timeout: 10_000,
  });
});

When("таблица чтений пачки свёрнута", async ({ page }) => {
  await page.getByTestId("counter-binding-mutations-toggle").click();
  await expect(page.getByTestId("counter-binding-mutations")).toHaveCount(0, {
    timeout: 10_000,
  });
});

When("подменяется нижний inset 48px на экране 390×600", async ({ page }) => {
  // A short viewport guarantees the progress step scrolls; with a tall one
  // the bar would sit in flow and the assertion would be vacuous.
  await page.setViewportSize({ width: 390, height: 600 });
  await page.evaluate(() =>
    document.documentElement.style.setProperty("--safe-bottom", "48px"),
  );
});

Then("ширина документа не превышает вьюпорт", async ({ page }) => {
  const size = await viewport(page);
  const width = await page.evaluate(() => document.documentElement.scrollWidth);
  const offenders = await page.evaluate(() =>
    Array.from(document.querySelectorAll("body *"))
      .filter(
        (el) => el.getBoundingClientRect().right > window.innerWidth + 0.5,
      )
      .slice(0, 12)
      .map((el) => ({
        tag: el.tagName,
        cls: String(el.className).slice(0, 90),
        id: el.getAttribute("data-testid"),
        right: Math.round(el.getBoundingClientRect().right),
      })),
  );
  expect(
    width,
    `document scrollWidth ${width} exceeds viewport ${size.width}; offenders: ${JSON.stringify(offenders)}`,
  ).toBeLessThanOrEqual(size.width);
});

Then("крайнее действие детали не касается правого края", async ({ page }) => {
  const size = await viewport(page);
  const actions = await rect(page, "counters-detail-actions-delete-btn");
  expect(actions.x + actions.width).toBeLessThanOrEqual(
    size.width - MIN_PAGE_PADDING + EDGE_TOLERANCE,
  );
});

Then(
  "шапка детали счётчика занимает две строки на мобильном",
  async ({ page }) => {
    const crumbs = await rect(page, "counters-detail-breadcrumbs");
    const actions = await rect(page, "counters-detail-actions-delete-btn");
    expect(crumbs.y + crumbs.height).toBeLessThanOrEqual(
      actions.y + EDGE_TOLERANCE,
    );
  },
);

Then(
  "шапка детали счётчика остаётся в одной строке на десктопе",
  async ({ page }) => {
    const crumbs = await rect(page, "counters-detail-breadcrumbs");
    const actions = await rect(page, "counters-detail-actions-delete-btn");
    expect(actions.y).toBeLessThan(crumbs.y + crumbs.height - EDGE_TOLERANCE);
    expect(crumbs.y).toBeLessThan(actions.y + actions.height - EDGE_TOLERANCE);
  },
);

Then("кнопки шага онбординга целиком внутри вьюпорта", async ({ page }) => {
  const size = await viewport(page);
  for (const id of ["onboarding-next", "onboarding-prev"]) {
    const box = await rect(page, id);
    expect(box.y, `${id} top`).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height, `${id} bottom`).toBeLessThanOrEqual(size.height);
  }
});

Then("подсказка шага темпа видна после прокрутки в конец", async ({ page }) => {
  await page.evaluate(() =>
    window.scrollTo(0, document.documentElement.scrollHeight),
  );
  const hint = await rect(page, "load-step-footer");
  const bar = await rect(page, "onboarding-actions");
  const size = await viewport(page);
  expect(hint.y).toBeGreaterThanOrEqual(0);
  expect(hint.y + hint.height).toBeLessThanOrEqual(size.height);
  expect(hint.y + hint.height).toBeLessThanOrEqual(bar.y + 2);
});

// ADR-027 height chain guard (uwuwu#2262): on a short onboarding step the
// action row must sit at the viewport bottom with only the three padding
// layers below it, and the step body must be centered between the stepper
// and the action row. The expected gap is the runtime sum of the three
// layers' computed padding-bottom, so token changes do not redden it — a
// broken height chain does (the gap grows by the freed viewport height).
Then(
  "футер онбординга прижат к низу и тело шага центрировано",
  async ({ page }) => {
    await expect(page.getByTestId("onboarding-actions")).toBeVisible({
      timeout: 15_000,
    });
    const m = await page.evaluate(() => {
      const rect = (el: Element) => el.getBoundingClientRect();
      const padBottom = (el: Element) =>
        parseFloat(getComputedStyle(el).paddingBottom);
      const pageEl = document.querySelector('[data-testid="onboarding-page"]')!;
      const cardEl = document.querySelector('[data-testid="onboarding-card"]')!;
      const contentEl = cardEl.querySelector(".card-layout-content")!;
      const actions = rect(
        document.querySelector('[data-testid="onboarding-actions"]')!,
      );
      const stepper = rect(
        document.querySelector('[data-testid="onboarding-stepper"]')!,
      );
      const bodyBox = document.querySelector(".onboarding-content")!;
      const bodyChild = rect(bodyBox.firstElementChild!);
      const workCenter = (stepper.bottom + actions.top) / 2;
      const bodyCenter = (bodyChild.top + bodyChild.bottom) / 2;
      return {
        gap: window.innerHeight - actions.bottom,
        expected: padBottom(pageEl) + padBottom(cardEl) + padBottom(contentEl),
        centerOffset: Math.abs(bodyCenter - workCenter),
        width: window.innerWidth,
      };
    });
    expect(
      Math.abs(m.gap - m.expected),
      `footer gap ${m.gap.toFixed(1)}px vs padding sum ${m.expected.toFixed(1)}px`,
    ).toBeLessThanOrEqual(8);
    const tolerance = m.width < 640 ? 32 : 48;
    expect(
      m.centerOffset,
      `step body center offset ${m.centerOffset.toFixed(1)}px > ${tolerance}px tolerance`,
    ).toBeLessThanOrEqual(tolerance);
  },
);

Then(
  "элемент {string} заканчивается выше полосы онбординга с зазором",
  async ({ page }, testId: string) => {
    await page.evaluate(() =>
      window.scrollTo(0, document.documentElement.scrollHeight),
    );
    const el = await rect(page, testId);
    const bar = await rect(page, "onboarding-actions");
    const scrollable = await page.evaluate(
      () =>
        document.documentElement.scrollHeight >
        document.documentElement.clientHeight,
    );
    const gap = bar.y - (el.y + el.height);
    expect(
      el.y,
      `${testId} must be above the viewport fold at max scroll`,
    ).toBeGreaterThanOrEqual(0);
    expect(
      gap,
      `${testId} must end at least 16px above the onboarding actions bar (scrollable=${scrollable})`,
    ).toBeGreaterThanOrEqual(16);
  },
);

When(
  "флаг согласия загрузки ресурсов снят и страница перезагружена",
  async ({ page }) => {
    await page.evaluate(() =>
      localStorage.removeItem("origa_resource_download_consented"),
    );
    await page.reload({ waitUntil: "domcontentloaded" });
    await expect(
      page.getByTestId("resource-consent-download-button"),
    ).toBeVisible({ timeout: 60_000 });
  },
);

Then("экран согласия отображается", async ({ page }) => {
  await expect(
    page.getByTestId("resource-consent-download-button"),
  ).toBeVisible({ timeout: 15_000 });
});

Then("фон экрана согласия полностью непрозрачен", async ({ page }) => {
  // The consent overlay root carries no testid; the download button does.
  // The overlay is its nearest .loading-overlay ancestor. Computed
  // backgroundColor serializes color-mix in a browser-specific format
  // (rgba(), rgb() or color(srgb ... / alpha)), so parse every form.
  const probe = await page
    .getByTestId("resource-consent-download-button")
    .evaluate((button) => {
      const overlay = button.closest(".loading-overlay");
      if (!overlay) return null;
      return getComputedStyle(overlay).backgroundColor;
    });
  expect(probe, "consent overlay must be found").not.toBeNull();
  const bg = probe!;
  let alpha: number | null = null;
  const fn = bg.match(/rgba?\(([^)]+)\)/);
  if (fn) {
    const parts = fn[1].split(",").map((p) => p.trim());
    alpha = parts.length === 4 ? Number.parseFloat(parts[3]) : 1;
  } else {
    const colorFn = bg.match(/color\(srgb\s+[^)]+\)/);
    if (colorFn) {
      const slash = colorFn[0].split("/");
      alpha = slash.length === 2 ? Number.parseFloat(slash[1]) : 1;
    }
  }
  expect(
    alpha,
    "consent overlay background must be fully opaque (alpha 1), so the shell navigation does not show through",
  ).toBe(1);
});

Then("навигация под экраном согласия не принимает клики", async ({ page }) => {
  const size = await viewport(page);
  for (const point of [
    { x: size.width / 2, y: size.height - 30 },
    { x: 30, y: size.height / 2 },
  ]) {
    const hit = await page.evaluate((p) => {
      const el = document.elementFromPoint(p.x, p.y);
      return {
        tag: el?.tagName ?? null,
        inNav:
          el?.closest('[data-testid="bottom-tab"], [data-testid="sidebar"]') !==
          null,
      };
    }, point);
    expect(
      hit.inNav,
      `point ${point.x},${point.y} must not hit shell navigation under the consent overlay (hit: ${hit.tag})`,
    ).toBe(false);
  }
});

Then("полоса действий оценивания не оформлена", async ({ page }) => {
  await expect(page.getByTestId("onboarding-scoring-step")).toBeVisible({
    timeout: 30_000,
  });
  const style = await page.getByTestId("onboarding-actions").evaluate((el) => {
    const css = getComputedStyle(el);
    return {
      position: css.position,
      borderTop: parseFloat(css.borderTopWidth),
      height: (el as HTMLElement).getBoundingClientRect().height,
      background: css.backgroundColor,
    };
  });
  expect(style.position).toBe("static");
  expect(style.borderTop).toBe(0);
  expect(style.height).toBeLessThanOrEqual(1);
  expect(style.background).toBe("rgba(0, 0, 0, 0)");
});

Then("пункт счётчиков в таббаре не обрезан", async ({ page }) => {
  const label = page.getByTestId("bottom-tab-tab-counters-label");
  await expect(label).toBeVisible();
  const clipped = await label.evaluate(
    (el, tolerance) =>
      (el as HTMLElement).scrollWidth >
      (el as HTMLElement).clientWidth + tolerance,
    ELLIPSIS_TOLERANCE,
  );
  expect(clipped, "counters tab label must not be ellipsized").toBe(false);
});

Then(
  "пункт счётчиков в сайдбаре сохраняет полное название",
  async ({ page }) => {
    const label = page.getByTestId("sidebar-tab-counters");
    await expect(label).toContainText(
      "\u0421\u0447\u0451\u0442\u043d\u044b\u0435 \u0441\u0443\u0444\u0444\u0438\u043a\u0441\u044b",
    );
  },
);

Then(
  "залипшая полоса онбординга держится над системной зоной",
  async ({ page }) => {
    try {
      const size = await viewport(page);
      const scrollable = await page.evaluate(
        () => document.documentElement.scrollHeight > window.innerHeight,
      );
      expect(
        scrollable,
        "the progress step must be taller than the viewport",
      ).toBe(true);
      const bar = page.getByTestId("onboarding-actions");
      expect(await bar.evaluate((el) => getComputedStyle(el).position)).toBe(
        "sticky",
      );
      const box = await bar.boundingBox();
      expect(box, "onboarding action bar must be rendered").not.toBeNull();
      // The bar covers the strip down to the viewport edge; the device
      // inset is its internal padding, so the buttons clear the zone.
      expect(box!.y + box!.height).toBeGreaterThanOrEqual(
        size.height - EDGE_TOLERANCE,
      );
      const next = await rect(page, "onboarding-next");
      expect(next.y + next.height).toBeLessThanOrEqual(
        size.height - DEVICE_INSET + EDGE_TOLERANCE,
      );
    } finally {
      await page.evaluate(() =>
        document.documentElement.style.removeProperty("--safe-bottom"),
      );
    }
  },
);

Then("под полосой онбординга нет контента", async ({ page }) => {
  const size = await viewport(page);
  // Measure while the bar is still pinned. At the very end of the page it
  // returns to flow and the padding below it is intentional.
  await page.evaluate(() => {
    const maxScroll =
      document.documentElement.scrollHeight - window.innerHeight;
    window.scrollTo(0, Math.max(0, maxScroll - 120));
  });
  const below = await page.evaluate((y) => {
    const bar = document.querySelector('[data-testid="onboarding-actions"]');
    const el = document.elementFromPoint(window.innerWidth / 2, y);
    return {
      isBar: el === bar || bar?.contains(el) === true,
      barBottom: bar?.getBoundingClientRect().bottom ?? null,
      tag: el?.tagName ?? null,
      cls: String(el?.className ?? "").slice(0, 120),
      id: el?.getAttribute("data-testid"),
    };
  }, size.height - 2);
  expect(
    below.isBar,
    `content shows below the sticky bar: ${JSON.stringify(below)}`,
  ).toBe(true);
});

Then("таблица пачки не имеет внутренней прокрутки", async ({ page }) => {
  const info = await page
    .getByTestId("counter-binding-mutations")
    .evaluate((el) => ({
      scrollHeight: el.scrollHeight,
      clientHeight: el.clientHeight,
    }));
  expect(info.scrollHeight).toBeLessThanOrEqual(info.clientHeight + 1);
});

Then("все строки таблицы пачки видны внутри обёртки", async ({ page }) => {
  const wrapper = page.getByTestId("counter-binding-mutations");
  // No wrapper scroll: the last row must already sit inside the wrapper
  // box in the initial layout (uwuwu#2256 — desktop cap removed).
  const rows =
    (await page.getByTestId("counter-mutations-row").count()) +
    (await page.getByTestId("counter-readings-row-answered").count());
  expect(rows, "таблица чтений 本: ровно 11 строк").toBe(11);
  const last = page.getByText("何×本", { exact: true });
  await expect(last).toBeVisible({ timeout: 5_000 });
  const box = await last.boundingBox();
  const wrapBox = await wrapper.boundingBox();
  expect(box, "the last readings row must be rendered").not.toBeNull();
  expect(wrapBox, "the readings wrapper must be rendered").not.toBeNull();
  expect(box!.y).toBeGreaterThanOrEqual(wrapBox!.y - EDGE_TOLERANCE);
  expect(box!.y + box!.height).toBeLessThanOrEqual(
    wrapBox!.y + wrapBox!.height + EDGE_TOLERANCE,
  );
});

Then(
  "кнопки рейтинга пачки достижимы после прокрутки окна",
  async ({ page }) => {
    const size = await viewport(page);
    await page
      .getByTestId("lesson-rating-btn-good")
      .evaluate((el) => el.scrollIntoView({ block: "center" }));
    for (const id of ["lesson-rating-btn-again", "lesson-rating-btn-good"]) {
      const box = await rect(page, id);
      expect(box.y, `${id} top`).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height, `${id} bottom`).toBeLessThanOrEqual(
        size.height,
      );
    }
  },
);

Then(
  "таблица пачки не имеет внутренней прокрутки на мобильном",
  async ({ page }) => {
    const info = await page
      .getByTestId("counter-binding-mutations")
      .evaluate((el) => ({
        scrollHeight: el.scrollHeight,
        clientHeight: el.clientHeight,
      }));
    expect(info.scrollHeight).toBeLessThanOrEqual(info.clientHeight + 1);
  },
);

Then("последняя строка таблицы пачки достижима", async ({ page }) => {
  const wrapper = page.getByTestId("counter-binding-mutations");
  await wrapper.evaluate((el) => el.scrollTo(0, el.scrollHeight));
  const last = page.getByText("何×本", { exact: true });
  await expect(last).toBeVisible({ timeout: 5_000 });
  const box = await last.boundingBox();
  const wrapBox = await wrapper.boundingBox();
  expect(box, "the last readings row must be rendered").not.toBeNull();
  expect(wrapBox, "the scroll wrapper must be rendered").not.toBeNull();
  expect(box!.y).toBeGreaterThanOrEqual(wrapBox!.y - EDGE_TOLERANCE);
  expect(box!.y + box!.height).toBeLessThanOrEqual(
    wrapBox!.y + wrapBox!.height + EDGE_TOLERANCE,
  );
});

Then("кнопки рейтинга пачки целиком внутри вьюпорта", async ({ page }) => {
  const size = await viewport(page);
  for (const id of ["lesson-rating-btn-again", "lesson-rating-btn-good"]) {
    const box = await rect(page, id);
    expect(box.y, `${id} top`).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height, `${id} bottom`).toBeLessThanOrEqual(size.height);
  }
});
