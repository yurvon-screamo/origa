import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { expectNoCtaInEmptyState } from "../../helpers/empty-state";
import { GrammarPage, WordsPage } from "../../pages";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";
import {
  brokenKinsokuLines,
  countSplitWords,
  measureCellLines,
  measureChains,
  measureRubyOverlap,
} from "../../helpers/kinsoku.ts";

async function addGrammarRule(page: Page, title: string): Promise<void> {
  const grammarPage = new GrammarPage(page);
  await grammarPage.goto();
  await expect(grammarPage.grammarPage).toBeVisible({ timeout: 15_000 });
  await grammarPage.openAddModal();
  await grammarPage.selectRule(title);
  await grammarPage.addSelectedRules();
  await expect(grammarPage.grammarGrid).toBeVisible({ timeout: 30_000 });
}

Given(
  "у пользователя есть добавленная грамматическая карточка",
  async ({ page }) => {
    await addGrammarRule(page, "～ます");
  },
);

// The mobile hero badge used to sit in the JP form row. A three-character
// rule never reaches the badge, so the guard needs a long N5 title here.
Given(
  "у пользователя есть добавленная грамматическая карточка с длинным названием",
  async ({ page }) => {
    await addGrammarRule(page, "～は～じゃありません");
  },
);

// Grammar practice (quiz) pulls questions from the user's own vocabulary that
// matches the rule (e.g. ます needs verb vocabulary). Without a matching word
// the practice session renders a "no words" empty state and the quiz tests
// can't exercise the option/next/complete flow.
Given("у пользователя есть слово для практики грамматики", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.goto();
  await wordsPage.expectWordsVisible();
  await wordsPage.openAddModal();
  // "私は本を読みます" tokenizes to 私 / 本 / 読む. 読む (yomu, "to read") is a
  // godan verb — the only token that conjugates with the ます rule, so we
  // must pick it specifically rather than relying on selectFirstWord.
  // Furigana annotations break pure-kanji matching (the item shows as
  // "読(ヨ)む"), so match on the Russian translation gloss instead.
  await wordsPage.enterText("私は本を読みます");
  await wordsPage.analyzeText();

  const yomuItem = wordsPage.drawer
    .getByTestId("words-drawer-item")
    .filter({ hasText: "читать" })
    .first();
  await expect(yomuItem).toBeVisible({ timeout: 10_000 });
  // analyze_text() pre-selects every token; click once to be sure the item
  // toggles to the desired state, then verify via its checkbox.
  await yomuItem.click();
  const yomuCheckbox = yomuItem.locator('input[type="checkbox"]');
  if (!(await yomuCheckbox.isChecked().catch(() => false))) {
    await yomuItem.click();
  }
  await expect(yomuCheckbox).toBeChecked({ timeout: 5_000 });

  await wordsPage.addSelectedWords();
  await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });

  // Practice session filters vocabulary by is_known_card || is_in_progress,
  // which excludes fresh "new" cards. Since new cards now enter SRS only
  // through the acquaintance hand (first review tomorrow), the fastest
  // deterministic path is mark-as-known right on the words page — no
  // lesson pass can promote a new card on the same day anymore.
  const yomuCard = page
    .getByTestId("words-card-item")
    .filter({ hasText: "читать" })
    .first();
  await expect(yomuCard).toBeVisible({ timeout: 10_000 });
  // «Знаю» переводит карту в статус Learned (stability 22 > порога 21),
  // и кнопка «Знаю» исчезает — это и есть признак, что отметка
  // доехала до хранилища и список перерисовался. Раньше здесь стояла
  // фиксированная пауза: она короче асинхронной записи, и практика
  // успевала открыться без слова.
  const markKnownBtn = yomuCard.getByTestId("words-card-item-mark-known-btn");
  await markKnownBtn.click();
  await expect(markKnownBtn).toBeHidden({ timeout: 15_000 });
});

When("пользователь открывает страницу грамматики", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await grammarPage.goto();
  await expect(grammarPage.grammarPage).toBeVisible({ timeout: 15_000 });
});

When("открывает добавление грамматики", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await grammarPage.openAddModal();
});

When("выбирает первый грамматический уровень N5", async ({}) => {
  // N5 is the default level when the drawer opens — no action needed.
});

When("подтверждает добавление грамматики", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  // The "add" button is disabled until at least one rule is selected. If a
  // previous step (e.g. "выбирает уровни грамматики N5 и N4") already
  // selected rules via selectAll, just submit; otherwise pick the canonical
  // first rule ("～ます") so the step is self-sufficient.
  if (await grammarPage.drawerAddBtn.isEnabled().catch(() => false)) {
    await grammarPage.addSelectedRules();
  } else {
    await grammarPage.selectRule("～ます");
    await grammarPage.addSelectedRules();
  }
});

When("нажимает кнопку выбора всех правил", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await grammarPage.selectAllRules();
});

When("выбирает уровни грамматики N5 и N4", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await grammarPage.selectLevel("N5");
  await grammarPage.selectAllRules();
  await grammarPage.selectLevel("N4");
  await grammarPage.selectAllRules();
});

Then("грамматическая карточка отображается в сетке", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await expect(grammarPage.grammarGrid).toBeVisible({ timeout: 30_000 });
  await expect(grammarPage.emptyState).not.toBeVisible();
});

Then("карточка правила — без второй рамки", async ({ page }) => {
  const ruleBox = page
    .locator('[data-testid="grammar-card-item"] .grammar-card-rule-box')
    .first();
  await expect(ruleBox).toBeVisible();
  // Якорь паттерна «двойная рамка» (задача 20261109231401): одна рамка на
  // карточку — её несёт .grammar-card; блок правила — контент без
  // собственной рамки и без offset-тени (::after).
  // Tailwind preflight задаёт всем элементам border-style: solid при
  // border-width: 0, поэтому отсутствие рамки проверяем шириной, а не
  // стилем; ::after отсутствует целиком — content: none.
  const styles = await ruleBox.evaluate((el) => {
    const computed = getComputedStyle(el);
    const after = getComputedStyle(el, "::after");
    return {
      borderTopWidth: computed.borderTopWidth,
      borderRightWidth: computed.borderRightWidth,
      borderBottomWidth: computed.borderBottomWidth,
      borderLeftWidth: computed.borderLeftWidth,
      afterContent: after.content,
    };
  });
  expect(styles.borderTopWidth).toBe("0px");
  expect(styles.borderRightWidth).toBe("0px");
  expect(styles.borderBottomWidth).toBe("0px");
  expect(styles.borderLeftWidth).toBe("0px");
  expect(styles.afterContent).toBe("none");
});

Then("отображается более одной грамматической карточки", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await grammarPage.expectMoreThanOneCard();
});

Then(
  "на странице грамматики отображается пустое состояние",
  async ({ page }) => {
    const grammarPage = new GrammarPage(page);
    await expect(grammarPage.emptyState).toBeVisible();
  },
);

Then(
  "в пустом состоянии нет кнопок добавления и подборок",
  async ({ page }) => {
    await expectNoCtaInEmptyState(page);
  },
);

When(
  "пользователь удаляет первую грамматическую карточку",
  async ({ page }) => {
    const grammarPage = new GrammarPage(page);
    await grammarPage.deleteCardByIndex(0);
  },
);

When(
  "пользователь отменяет удаление первой грамматической карточки",
  async ({ page }) => {
    const grammarPage = new GrammarPage(page);
    await grammarPage.cancelDeleteCardByIndex(0);
  },
);

When(
  "пользователь ищет грамматику {string}",
  async ({ page }, query: string) => {
    const grammarPage = new GrammarPage(page);
    await grammarPage.searchGrammar(query);
  },
);

Then("грамматическая сетка пуста", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await expect(grammarPage.emptyState).toBeVisible({ timeout: 10_000 });
});

When("нажимает кнопку перехода на главную", async ({ page }) => {
  await page.goto("/home");
  await page.waitForURL(/\/home$/, { timeout: 10_000 });
});

When(
  "пользователь отмечает первую грамматику как известную",
  async ({ page }) => {
    const grammarPage = new GrammarPage(page);
    await grammarPage.markCardAsKnownByIndex(0);
  },
);

When("пользователь открывает детали первой грамматики", async ({ page }) => {
  // Other Given steps (e.g. word setup) may have left the user on /words;
  // make sure we are on the grammar list before drilling into a card.
  if (!page.url().includes("/grammar/")) {
    const grammarPage = new GrammarPage(page);
    await grammarPage.goto();
    await expect(grammarPage.grammarPage).toBeVisible({ timeout: 15_000 });
  }
  await page.getByTestId("grammar-card-item").first().click();
  await page.waitForURL(/\/grammar\//, { timeout: 10_000 });
});

Then("отображается страница деталей грамматики", async ({ page }) => {
  await page.waitForURL(/\/grammar\//, { timeout: 10_000 });
  await expect(page.getByTestId("grammar-detail-container")).toBeVisible({
    timeout: 15_000,
  });
});

Then("отображается содержимое деталей грамматики", async ({ page }) => {
  await page.waitForURL(/\/grammar\//, { timeout: 10_000 });
  await expect(page.getByTestId("grammar-detail-container")).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.getByTestId("grammar-detail-breadcrumbs")).toBeVisible({
    timeout: 5_000,
  });
});

When("нажимает хлебные крошки", async ({ page }) => {
  await page.getByTestId("grammar-detail-breadcrumbs-back").click();
  await page.waitForURL(/\/grammar$/, { timeout: 10_000 });
});

Given("у пользователя есть много грамматических карточек", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await grammarPage.goto();
  await expect(grammarPage.grammarPage).toBeVisible({ timeout: 15_000 });
  await grammarPage.openAddModal();
  await grammarPage.selectLevel("N5");
  await grammarPage.selectAllRules();
  await grammarPage.selectLevel("N4");
  await grammarPage.selectAllRules();
  await grammarPage.selectLevel("N3");
  await grammarPage.selectAllRules();
  await grammarPage.addSelectedRules();
});

async function seedGrammarRule(page: Page, ruleId: string): Promise<void> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, unknown> };
  };
  user.knowledge_set ??= {};
  const cardId = "01JCAHGP8PDPMSG05VZE3S45EN";
  user.knowledge_set.study_cards = {
    [cardId]: {
      card_id: cardId,
      card: { Grammar: { rule_id: ruleId } },
      memory_history: {},
      is_favorite: false,
      perfect_streak_since_known: 0,
      favorite_changed_at: null,
    },
  };
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.reload({ waitUntil: "domcontentloaded" });
}

Given(
  "у пользователя есть правило с широкой таблицей образования",
  async ({ page }) => {
    // The ~ます preset fits every container. Seed a wide rule instead so the
    // scroll container is actually exercised.
    await seedGrammarRule(page, "01KV2C261V6FFAJNQRWK0WAE63");
  },
);

Given(
  "у пользователя есть правило с малой каной в таблице",
  async ({ page }) => {
    // The wide ~ながら rule has no small kana at all. This N5 preset breaks a
    // chain before ゃ / ー when `strict` is absent.
    await seedGrammarRule(page, "01G00000000000000004000000");
  },
);

function visibleHowToForm(page: Page) {
  // Desktop and mobile detail components both mount; only one is visible.
  return page.locator('[data-testid="grammar-how-to-form"]:visible').first();
}

Then(
  "таблица образования не ломает вёрстку на мобильном и десктопе",
  async ({ page }) => {
    for (const size of [
      { width: 390, height: 844 },
      { width: 1280, height: 800 },
    ]) {
      await page.setViewportSize(size);
      await page.reload({ waitUntil: "domcontentloaded" });
      const card = visibleHowToForm(page);
      await expect(card).toBeVisible({ timeout: 15_000 });

      const geometry = await card.evaluate((node) => {
        const wrapper = node.querySelector<HTMLElement>(
          ".markdown-table-scroll > div",
        );
        const table = node.querySelector("table");
        if (!wrapper || !table) return null;
        const style = getComputedStyle(table.querySelector("td, th")!);
        return {
          tableWidth: table.getBoundingClientRect().width,
          wrapperWidth: wrapper.clientWidth,
          wrapperScrollWidth: wrapper.scrollWidth,
          cardWidth: node.getBoundingClientRect().width,
          documentWidth: document.documentElement.scrollWidth,
          viewportWidth: document.documentElement.clientWidth,
          wordBreak: style.wordBreak,
          overflowWrap: style.overflowWrap,
          lineBreak: style.lineBreak,
        };
      });

      expect(
        geometry,
        "таблица «Как образовать» должна быть на детали",
      ).not.toBeNull();
      const g = geometry!;
      expect(await countSplitWords(card), "русские слова не рвутся").toBe(0);
      // uwuwu#2257 superseded the #1938 pin: `normal` still let CJK chains
      // shrink the cell to one glyph, so the scroll never engaged. The
      // no-split / no-page-widening behavior above is the contract; the
      // mechanism inside the scroll area is now keep-all.
      expect(g.wordBreak).toBe("keep-all");
      expect(g.overflowWrap).toBe("normal");
      expect(g.lineBreak).toBe("strict");
      expect(g.documentWidth, "страница не расширяется таблицей").toBe(
        g.viewportWidth,
      );
      if (size.width === 390) {
        expect(
          g.tableWidth,
          "широкая таблица действительно шире карточки",
        ).toBeGreaterThan(g.wrapperWidth);
        expect(
          g.wrapperScrollWidth,
          "контейнер реально прокручивается",
        ).toBeGreaterThan(g.wrapperWidth);
      } else {
        expect(
          g.tableWidth,
          "на десктопе таблица помещается в карточку",
        ).toBeLessThanOrEqual(g.cardWidth);
        expect(g.wrapperScrollWidth).toBeLessThanOrEqual(g.wrapperWidth + 1);
      }
    }
  },
);

Then("kinsoku в ячейках таблицы не ломает слова", async ({ page }) => {
  for (const size of [
    { width: 390, height: 844 },
    { width: 1280, height: 800 },
  ]) {
    await page.setViewportSize(size);
    await page.reload({ waitUntil: "domcontentloaded" });
    const card = visibleHowToForm(page);
    await expect(card).toBeVisible({ timeout: 15_000 });
    const { lines } = await measureCellLines(card);
    expect(
      brokenKinsokuLines(lines),
      `строка начинается с малой каны при ${size.width}px`,
    ).toEqual([]);
    expect(await countSplitWords(card), "русские слова не рвутся").toBe(0);
  }
});

// Chains of the seeded rule (id in the Given below, corpus grammar[1]):
// no explicit separators inside, so UAX #14 must not break them across
// lines — the table scrolls horizontally instead (uwuwu#2257).
const TABLE_CHAINS = [
  "じゃありません",
  "田中さんは先生じゃありません",
  "これは私のノートじゃありません",
];

Then("японские цепочки таблицы лежат в одной строке", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.reload({ waitUntil: "domcontentloaded" });
  const card = visibleHowToForm(page);
  await expect(card).toBeVisible({ timeout: 15_000 });
  const report = await measureChains(card, TABLE_CHAINS);
  for (const entry of report) {
    expect(
      entry.lines,
      `цепочка не найдена в таблице: ${entry.chain}`,
    ).toBeGreaterThan(0);
    expect(
      entry.lines,
      `японская цепочка разорвана между строками: ${entry.chain}`,
    ).toBe(1);
  }
});

Then("фуригана таблицы не пересекает строку выше", async ({ page }) => {
  const card = visibleHowToForm(page);
  await expect(card).toBeVisible({ timeout: 15_000 });
  const overlap = await measureRubyOverlap(card);
  expect(
    overlap,
    "аннотация фуриганы пересекает строку выше в той же ячейке",
  ).toBeLessThanOrEqual(1);
});

Then(
  "между сеткой деталей и карточкой «Потренировать» есть зазор",
  async ({ page }) => {
    // The detail renders asynchronously: a measurement taken right after
    // the navigation read a DOM without the practice card and failed with
    // «не найдена» once in two CI runs of one commit (uwuwu#3469). Wait for
    // both measured elements; the measurement and its threshold below are
    // unchanged.
    const practiceTitle = page
      .locator(".grammar-detail-section-title", { hasText: /^Потренировать$/ })
      .last();
    await expect(practiceTitle).toBeVisible({ timeout: 15_000 });
    await expect(page.locator(".grammar-detail-grid").last()).toBeVisible({
      timeout: 15_000,
    });
    const geometry = await page.evaluate(() => {
      const title = [
        ...document.querySelectorAll(".grammar-detail-section-title"),
      ]
        .filter(
          (el) =>
            el.textContent?.trim() === "Потренировать" &&
            el.getBoundingClientRect().width > 0,
        )
        .at(-1);
      const practiceCard = title?.closest(".grammar-detail-section-card");
      const grid = document.querySelector(".grammar-detail-grid");
      if (!practiceCard || !grid) return null;
      return {
        gap:
          practiceCard.getBoundingClientRect().top -
          grid.getBoundingClientRect().bottom,
      };
    });
    expect(
      geometry,
      "карточка «Потренировать» не найдена на детали",
    ).not.toBeNull();
    expect(
      geometry!.gap,
      "карточка практики приклеена к сетке деталей",
    ).toBeGreaterThanOrEqual(8);
  },
);

Then("перед бейджем после «Вежливость» есть пробел", async ({ page }) => {
  const container = page.getByTestId("grammar-detail-container");
  await expect(container).toBeVisible({ timeout: 15_000 });
  const text = await container.evaluate((node) =>
    (node.textContent ?? "").replace(/\s+/gu, " "),
  );
  // Exact corpus line (rule ～ます, Russian explanation): the bold heading
  // is followed by a softbreak and the inline-code badge with a FULLWIDTH
  // tilde (U+FF5E) — a halfwidth "~ます" search would miss it (uwuwu#2257).
  expect(text).toContain("Вежливость ～ます —");
});

When("отвечает на первый вопрос практики", async ({ page }) => {
  const option = page.getByTestId("grammar-practice-option-0");
  await expect(option).toBeVisible({ timeout: 10_000 });
  await option.click();
  await expect(page.getByTestId("grammar-practice-next-btn")).toBeVisible({
    timeout: 10_000,
  });
});

Then("подсказка хоткея практики локализована", async ({ page }) => {
  const hint = page
    .getByTestId("grammar-practice-next-btn")
    .locator(".kbd-hint");
  await expect(hint).toBeVisible({ timeout: 10_000 });
  await expect(hint).toHaveText("[Пробел]");
});

Given("у пользователя есть грамматика нескольких уровней", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  await grammarPage.goto();
  await expect(grammarPage.grammarPage).toBeVisible({ timeout: 15_000 });
  await grammarPage.openAddModal();
  // Pick all N5 rules, then at least one N4 rule — guarantees both
  // grid-N5 and grid-N4 sections render. N4 click is fail-fast: if N4
  // data is missing on CDN, the test fails here with a clear cause
  // rather than later at the `grammar-grid-N4` visibility assertion.
  await grammarPage.selectLevel("N5");
  await grammarPage.selectAllRules();
  await grammarPage.selectLevel("N4");
  const n4First = grammarPage.drawer.getByTestId("grammar-drawer-item").first();
  await expect(n4First).toBeVisible({ timeout: 10_000 });
  await n4First.click();
  await grammarPage.addSelectedRules();
  await expect(grammarPage.grammarGrid).toBeVisible({ timeout: 30_000 });
});

const JLPT_BANDS: Record<string, string[]> = {
  N5: ["a1-1", "a1-2", "a1-3"],
  N4: ["a2-1", "a2-2", "a2-3"],
  N3: ["b1-1", "b1-2", "b1-3"],
  N2: ["b2-1", "b2-2", "b2-3"],
  N1: ["c1-1", "c1-2", "c1-3"],
};
const ALL_STEP_SUFFIXES = [
  "a1-1", "a1-2", "a1-3", "a2-1", "a2-2", "a2-3",
  "b1-1", "b1-2", "b1-3", "b2-1", "b2-2", "b2-3",
  "c1-1", "c1-2", "c1-3", "c2", "other",
];

When(
  "выбирает фильтр уровня грамматики {string}",
  async ({ page }, level: string) => {
    const tiers = JLPT_BANDS[level];
    await page
      .locator(
        tiers
          .map((tier) => `[data-testid="grammar-filter-step-${tier}"]`)
          .join(", "),
      )
      .first()
      .click({ timeout: 30_000 });
  },
);

Then(
  "отображается только группа грамматики уровня {string}",
  async ({ page }, level: string) => {
    const bandTiers = JLPT_BANDS[level];
    const visible: string[] = [];
    for (const suffix of ALL_STEP_SUFFIXES) {
      if (
        await page
          .getByTestId(`grammar-grid-${suffix}`)
          .isVisible()
          .catch(() => false)
      ) {
        visible.push(suffix);
      }
    }
    expect(visible.length, "хотя бы одна группа полосы видна").toBeGreaterThan(0);
    for (const suffix of visible) {
      expect(
        bandTiers,
        `видимая группа ${suffix} принадлежит полосе уровня ${level}`,
      ).toContain(suffix);
    }
  },
);

// ─── List state persistence (filters / pagination / scroll across navigation)

When(
  "пользователь открывает детали видимой грамматической карточки",
  async ({ page }) => {
    // A regular locator click would auto-scroll the target into view (often
    // the list top), destroying the scroll position the scenario is saving.
    // Find a card that is already FULLY inside the viewport and click it —
    // no auto-scrolling happens for an element that is on screen.
    const cards = page.getByTestId("grammar-card-item");
    // A list that has not rendered yet counts as 0 cards and ends with the
    // «no fully visible grammar card» error below — wait for the list first.
    await expect(cards.first()).toBeVisible({ timeout: 15_000 });
    const total = await cards.count();
    const viewport = page.viewportSize() ?? { width: 1280, height: 720 };
    for (let i = 0; i < total; i++) {
      const box = await cards.nth(i).boundingBox();
      if (
        box &&
        box.y >= 0 &&
        box.x >= 0 &&
        box.y + box.height <= viewport.height &&
        box.x + box.width <= viewport.width
      ) {
        await cards.nth(i).locator("a").first().click();
        await page.waitForURL(/\/grammar\//, { timeout: 10_000 });
        return;
      }
    }
    throw new Error("no fully visible grammar card found in the viewport");
  },
);

When(
  "прокручивает список грамматики до позиции {int}",
  async ({ page }, y: number) => {
    await page.evaluate((target) => window.scrollTo(0, target), y);
    await expect
      .poll(async () => page.evaluate(() => window.scrollY), { timeout: 5_000 })
      .toBeGreaterThanOrEqual(y);
  },
);

Then(
  "позиция прокрутки грамматики восстановлена до {int}",
  async ({ page }, y: number) => {
    const tolerance = 150;
    // Two-sided tolerance: an undershoot means no restore, an overshoot
    // past the tolerance means the native browser restoration or a height
    // drift moved the user elsewhere — both are regressions.
    await expect
      .poll(
        async () => {
          const current = await page.evaluate(() => window.scrollY);
          return Math.abs(current - y) <= tolerance;
        },
        { timeout: 10_000 },
      )
      .toBe(true);
  },
);

Then(
  "в сетке грамматики отображается более {int} карточек",
  async ({ page }, count: number) => {
    await expect
      .poll(async () => page.getByTestId("grammar-card-item").count(), {
        timeout: 10_000,
      })
      .toBeGreaterThan(count);
  },
);

Then(
  "в сетке грамматики отображается ровно {int} карточек",
  async ({ page }, count: number) => {
    // Falsifies a broken visible-count reset: a stale count of 100 would
    // never shrink back to the default 50 rendered cards.
    await expect(page.getByTestId("grammar-card-item")).toHaveCount(count, {
      timeout: 10_000,
    });
  },
);
