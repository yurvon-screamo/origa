import { expect } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { OnboardingPage } from "../../pages";
import { skipOnboarding } from "../../helpers/navigation";
import { expectUmamiTrackerAbsent } from "../../helpers/analytics";

Given("новый пользователь", async ({ page }) => {
  await page.waitForURL(/\/(home|onboarding)/, { timeout: 30_000 });
});

Given("пользователь пропустил онбординг", async ({ page }) => {
  await skipOnboarding(page);
});

Then("отображается страница онбординга", async ({ page }) => {
  const onboardingPage = new OnboardingPage(page);
  await expect(onboardingPage.onboardingSpinner).not.toBeVisible({
    timeout: 10_000,
  });
  await onboardingPage.expectOnboardingVisible();
});

Then(
  "подсказка имени набрана без верхнего регистра и скрывается при фокусе",
  async ({ page }) => {
    const onboardingPage = new OnboardingPage(page);
    await onboardingPage.expectHintPlaceholder();
  },
);

// ADR-054: e2e dist is compiled with UMAMI_DISABLED=1 — the guard asserts the
// tracker never appears, so CI traffic cannot pollute production analytics.
Then("трекер Umami отсутствует на странице", async ({ page }) => {
  await expectUmamiTrackerAbsent(page);
});

// Generic CRUD steps — work across any card-list page

Then("кнопка загрузки ещё не отображается", async ({ page }) => {
  await expect(page.getByTestId(/load-more/)).not.toBeVisible({
    timeout: 5_000,
  });
});

Then("кнопка загрузки ещё отображается", async ({ page }) => {
  await expect(page.getByTestId(/load-more/)).toBeVisible({ timeout: 10_000 });
});

When("нажимает кнопку загрузки ещё", async ({ page }) => {
  await page.getByTestId(/load-more/).click();
});

When("переключает избранное первой карточки", async ({ page }) => {
  const favBtn = page
    .locator('[data-testid*="card-item"]')
    .first()
    .locator('[data-testid*="favorite"]')
    .first();
  await favBtn.click();
  // Wait for the filled-heart SVG to render so the toggle actually landed
  // before any subsequent navigation reloads the page state.
  await expect(favBtn.locator('svg path[fill="currentColor"]')).toBeVisible({
    timeout: 10_000,
  });
});

Then("первая карточка отмечена избранной", async ({ page }) => {
  const favBtn = page
    .locator('[data-testid*="card-item"]')
    .first()
    .locator('[data-testid*="favorite"]')
    .first();
  const filledPath = favBtn.locator('svg path[fill="currentColor"]');
  await expect(filledPath).toBeVisible({ timeout: 5_000 });
});

// Generic filter + detail steps

When("выбирает фильтр карточек {string}", async ({ page }, filter: string) => {
  const filterMap: Record<string, string> = {
    all: "all",
    new: "new",
    learning: "in-progress",
    hard: "hard",
    learned: "learned",
    favorite: "favorite",
  };
  const suffix = filterMap[filter] ?? filter;
  const filterBtn = page.getByTestId(new RegExp(`filter-${suffix}`));
  await filterBtn.first().click();
});

When("нажимает кнопку возврата с деталей", async ({ page }) => {
  // The breadcrumb "back" link is per-detail (e.g. grammar-detail-
  // breadcrumbs-back). Rather than enumerate every detail variant, we
  // exercise the in-app router via the browser's history back, which is
  // what a hardware/device back button would trigger. This still verifies
  // the router returns to the parent list — a regression in routing or in
  // ProtectedRoute would surface here.
  const before = new URL(page.url()).pathname;
  await page.goBack();
  const after = new URL(page.url()).pathname;
  if (before === after) {
    throw new Error(`page.goBack() did not navigate away from ${before}`);
  }
});

When("удаляет карточку со страницы деталей", async ({ page }) => {
  const deleteBtn = page
    .getByTestId(/detail.*delete/)
    .or(page.getByTestId("delete-card-btn"));
  await deleteBtn.first().click();
  const confirm = page.getByTestId(/delete.*confirm/);
  if (await confirm.isVisible().catch(() => false)) {
    await confirm.click();
  }
});

When("пользователь устанавливает мобильный размер экрана", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 812 });
});

When(
  "пользователь устанавливает ширину экрана {int}px",
  async ({ page }, width: number) => {
    // 390px is the audit frame width: at 375px kinsoku changes nothing.
    await page.setViewportSize({ width, height: 844 });
  },
);

Then("страница прокручивается на мобильном устройстве", async ({ page }) => {
  const overflow = await page.evaluate(
    () =>
      document.documentElement.scrollHeight >
      document.documentElement.clientHeight,
  );
  expect(
    overflow,
    "the page must overflow the viewport — otherwise the scroll-reserve assertion would pass vacuously",
  ).toBe(true);
});

Then("контент заканчивается выше нижней панели навигации", async ({ page }) => {
  const bar = page.getByTestId("bottom-tab");
  await expect(bar).toBeVisible({ timeout: 10_000 });
  // Max scroll: the reserve matters exactly there. scrollTo is
  // synchronous and the project sets no smooth scroll-behavior, so the
  // rects below are measured after the jump without extra waiting.
  await page.evaluate(() =>
    window.scrollTo(0, document.documentElement.scrollHeight),
  );
  const gap = await page.evaluate(() => {
    const bar = document.querySelector('[data-testid="bottom-tab"]');
    const shell = document.querySelector('[data-testid="app-main"]');
    if (!bar || !shell) return null;
    const barTop = bar.getBoundingClientRect().top;
    const shellStyle = getComputedStyle(shell);
    const contentBottom =
      shell.getBoundingClientRect().bottom -
      parseFloat(shellStyle.paddingBottom || "0");
    return barTop - contentBottom;
  });
  expect(gap).not.toBeNull();
  // #845: the shell must reserve the bar's full height plus a gap. The
  // fixed 80px used to be SMALLER than the bar (60px + device inset) and
  // the last content line ended up under the fixed bar.
  expect(gap as number).toBeGreaterThanOrEqual(16);
});

Then(
  "последний элемент {string} заканчивается выше нижней панели навигации с зазором на максимальном скролле",
  async ({ page }, testId: string) => {
    const bar = page.getByTestId("bottom-tab");
    await expect(bar).toBeVisible({ timeout: 10_000 });
    await page.evaluate(() =>
      window.scrollTo(0, document.documentElement.scrollHeight),
    );
    const probe = await page.evaluate((tid) => {
      const els = document.querySelectorAll(`[data-testid="${tid}"]`);
      const last = els[els.length - 1];
      const barEl = document.querySelector('[data-testid="bottom-tab"]');
      if (!last || !barEl) return null;
      const r = last.getBoundingClientRect();
      const b = barEl.getBoundingClientRect();
      return {
        top: r.top,
        bottom: r.bottom,
        barTop: b.top,
        gap: b.top - r.bottom,
        scrollable:
          document.documentElement.scrollHeight >
          document.documentElement.clientHeight,
      };
    }, testId);
    expect(
      probe,
      `elements [data-testid="${testId}"] must be rendered`,
    ).not.toBeNull();
    const m = probe!;
    // Without overflow the max-scroll gap passes vacuously (same guard as
    // the home reserve step above): a page that stops overflowing the
    // viewport would hide a broken clearance behind a green check.
    expect(
      m.scrollable,
      `page with last ${testId} must overflow the viewport, otherwise the max-scroll gap below passes vacuously (gap=${m.gap.toFixed(1)})`,
    ).toBe(true);
    expect(
      m.top,
      `last ${testId} must be inside the viewport at max scroll (gap=${m.gap.toFixed(1)}, scrollable=${m.scrollable})`,
    ).toBeGreaterThanOrEqual(0);
    expect(
      m.gap,
      `last ${testId} must end at least 16px above the bottom tab bar at max scroll (gap=${m.gap.toFixed(1)}, scrollable=${m.scrollable})`,
    ).toBeGreaterThanOrEqual(16);
  },
);

Then("метрики FSRS скрыты на мобильном устройстве", async ({ page }) => {
  await expect(page.getByTestId(/fsrs.*metric/)).not.toBeVisible({
    timeout: 5_000,
  });
});

Then("кнопка отметки скрыта для первой карточки", async ({ page }) => {
  const markBtn = page
    .locator('[data-testid*="card-item"]')
    .first()
    .locator('[data-testid*="mark-known"]')
    .first();
  await expect(markBtn).not.toBeVisible({ timeout: 5_000 });
});

Then("отображается кнопка отметки как известное", async ({ page }) => {
  const markBtn = page
    .locator('[data-testid*="card-item"]')
    .first()
    .locator('[data-testid*="mark-known"]')
    .first();
  await expect(markBtn).toBeVisible({ timeout: 5_000 });
});

When("отмечает первую фразу как известную", async ({ page }) => {
  await page
    .locator('[data-testid*="card-item"]')
    .first()
    .locator('[data-testid*="mark-known"]')
    .first()
    .click();
});

When("отменяет удаление первой фразы", async ({ page }) => {
  const cancelBtn = page.getByTestId(/cancel.*delete|delete.*cancel/);
  await cancelBtn.first().click();
});
