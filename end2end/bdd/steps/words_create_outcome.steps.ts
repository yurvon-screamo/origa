import { readFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { end2endRoot } from "../../helpers/paths";
import { HomePage, WordsPage } from "../../pages";

/**
 * Итог заведения слов из текста (uwuwu#3461): страница учебника (~96 слов),
 * тост результата, счётчик главной без перезапуска, повторный анализ.
 * Фикстура та же, что в journey-тесте домена
 * (`origa/tests/fixtures/textbook_page_n4.txt`).
 */
const PAGE: string = readFileSync(
  path.join(
    end2endRoot,
    "..",
    "origa",
    "tests",
    "fixtures",
    "textbook_page_n4.txt",
  ),
  "utf8",
);

/** Состояние сценария: по странице теста, не в переменных модуля. */
interface OutcomeState {
  /** Слова к заведению из первого анализа (зависит от языка пользователя). */
  addable: number;
  /** Строка превью первого прохода: тот же текст даёт ту же строку. */
  firstPreview: PreviewSummary;
  /** Строки с бейджем счётного суффикса: заведутся counter-картой, не словом. */
  counterRows: number;
  /** Главная до заведения: число «новых» и «всего». */
  homeBefore: HomeCounts;
}

interface HomeCounts {
  newWords: number;
  total: number;
}

const state = new Map<Page, OutcomeState>();

const stateOf = (page: Page): OutcomeState => {
  const found = state.get(page);
  if (found === undefined) {
    throw new Error(
      "the scenario skipped «превью показывает не меньше 80 слов»",
    );
  }
  return found;
};

interface PreviewSummary {
  total: number;
  addable: number;
}

async function readPreview(page: Page): Promise<PreviewSummary> {
  const text = await page.getByTestId("words-drawer-preview").innerText();
  const match = text.match(/Найдено (\d+) слов(?:а)?: можно завести (\d+)$/);
  if (match === null) {
    throw new Error(`unexpected preview summary: ${text}`);
  }
  return { total: Number(match[1]), addable: Number(match[2]) };
}

/** Все карточки списка, с догрузкой страниц через «Загрузить ещё». */
async function readStoredCardCount(page: Page): Promise<number> {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 15_000 });
  let count = await wordsPage.getCardCount();
  for (let i = 0; i < 20 && (await wordsPage.isLoadMoreVisible()); i++) {
    await wordsPage.clickLoadMore();
    await expect
      .poll(
        async () =>
          (await wordsPage.getCardCount()) > count ||
          !(await wordsPage.isLoadMoreVisible()),
        { timeout: 15_000 },
      )
      .toBe(true);
    const grown = await wordsPage.getCardCount();
    if (grown === count) {
      break;
    }
    count = grown;
  }
  return count;
}

/** Число «новых» и «всего» на карточке обзора главной. */
async function readHomeCounts(page: Page): Promise<HomeCounts> {
  const overview = page.getByTestId("home-today-overview");
  await expect(overview).toBeVisible({ timeout: 15_000 });
  // «Новые» — первый span числа карточки (без дельты).
  const newWords = Number(
    await overview
      .locator(".status-card--new .status-number > span")
      .first()
      .innerText(),
  );
  const totalMatch = (await overview.innerText()).match(/всего\s+(\d+)/i);
  if (totalMatch === null || Number.isNaN(newWords)) {
    throw new Error(
      `home overview has no readable counters: ${await overview.innerText()}`,
    );
  }
  return { newWords, total: Number(totalMatch[1]) };
}

/** Возврат на главную по навигации приложения, без перезагрузки страницы. */
async function navigateHomeInApp(page: Page): Promise<void> {
  const homePage = new HomePage(page);
  // Sidebar скрыт на мобильном, нижняя панель — на десктопе.
  if (await homePage.bottomTabHome.isVisible().catch(() => false)) {
    await homePage.navigateViaBottomTab("home");
  } else {
    await homePage.sidebarHome.click();
  }
  await homePage.expectHomeVisible();
}

async function submitAllChecked(page: Page): Promise<void> {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.drawerAddBtn).toBeEnabled({ timeout: 10_000 });
  await wordsPage.drawerAddBtn.click({ timeout: 5_000 });
  await expect(page.locator(".toast-message")).toBeVisible({ timeout: 20_000 });
}

Given("запомнил число новых слов на главной", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.goto();
  await homePage.expectHomeVisible();
  state.set(page, {
    addable: 0,
    firstPreview: { total: 0, addable: 0 },
    counterRows: 0,
    homeBefore: await readHomeCounts(page),
  });
});

When("вводит страницу учебника для анализа", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.openAddModal();
  await wordsPage.enterText(PAGE);
  await wordsPage.analyzeText();
});

Then(
  "превью показывает не меньше 80 слов, все к заведению",
  async ({ page }) => {
    const preview = await readPreview(page);
    expect(preview.addable).toBeGreaterThanOrEqual(80);
    expect(preview.addable).toBe(preview.total);
    const current = stateOf(page);
    current.firstPreview = preview;
    current.addable = preview.addable;
    current.counterRows = await page
      .getByTestId("analyzed-counter-badge")
      .count();
  },
);

Then("превью показывает те же слова и 0 к заведению", async ({ page }) => {
  const preview = await readPreview(page);
  expect(preview.total).toBe(stateOf(page).firstPreview.total);
  expect(preview.addable).toBe(0);
});

Then(
  "превью показывает {int} слова и {int} к заведению",
  async ({ page }, total, addable) => {
    await expect
      .poll(async () => await readPreview(page), { timeout: 15_000 })
      .toEqual({ total, addable });
  },
);

Then("в превью нет строки про словарную статью", async ({ page }) => {
  await expect(page.getByTestId("words-drawer-preview")).not.toContainText(
    "словарной статьи",
  );
});

Then("кнопка добавления неактивна", async ({ page }) => {
  await expect(new WordsPage(page).drawerAddBtn).toBeDisabled();
});

When("подтверждает добавление всех выбранных слов", async ({ page }) => {
  await submitAllChecked(page);
});

Then(
  "тост результата сообщает заведённое число без пропусков",
  async ({ page }) => {
    await expect(page.locator(".toast-message")).toHaveText(
      new RegExp(
        `^Заведено ${stateOf(page).addable}, пропущено 0, не удалось 0$`,
      ),
    );
  },
);

Then("в сетке слов все заведённые слова", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.drawer).not.toBeVisible({ timeout: 10_000 });
  await expect
    .poll(async () => await readStoredCardCount(page), { timeout: 30_000 })
    .toBe(stateOf(page).addable - stateOf(page).counterRows);
});

When("возвращается на главную по навигации приложения", async ({ page }) => {
  await navigateHomeInApp(page);
});

Then(
  "число новых слов на главной выросло на заведённое число без перезагрузки",
  async ({ page }) => {
    const { addable, homeBefore } = stateOf(page);
    await expect
      .poll(
        async () => (await readHomeCounts(page)).newWords - homeBefore.newWords,
        {
          timeout: 15_000,
        },
      )
      .toBe(addable);
    expect((await readHomeCounts(page)).total - homeBefore.total).toBe(addable);
    stateOf(page).homeBefore = await readHomeCounts(page);
  },
);

Then(
  "после перезагрузки главное число новых слов сохраняется",
  async ({ page }) => {
    const homePage = new HomePage(page);
    await homePage.goto();
    await homePage.expectHomeVisible();
    await expect
      .poll(async () => await readHomeCounts(page), { timeout: 15_000 })
      .toEqual(stateOf(page).homeBefore);
  },
);
