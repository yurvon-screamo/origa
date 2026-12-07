import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { GrammarPage, WordsPage } from "../../pages";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";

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

Given(
  "у пользователя есть правило с широкой таблицей образования",
  async ({ page }) => {
    // The ~ます preset fits every container. Seed a wide rule instead so the
    // scroll container is actually exercised (review round 1, C3).
    const stored = await readStoredUser(page);
    const user = JSON.parse(stored.value) as {
      knowledge_set?: { study_cards?: Record<string, unknown> };
    };
    user.knowledge_set ??= {};
    const cardId = "01JCAHGP8PDPMSG05VZE3S45EN";
    user.knowledge_set.study_cards = {
      [cardId]: {
        card_id: cardId,
        card: { Grammar: { rule_id: "01KV2C261V6FFAJNQRWK0WAE63" } },
        memory_history: {},
        is_favorite: false,
        perfect_streak_since_known: 0,
        favorite_changed_at: null,
      },
    };
    await writeStoredUser(page, stored.key, JSON.stringify(user));
    await page.reload({ waitUntil: "domcontentloaded" });
  },
);

Then(
  "таблица образования не ломает вёрстку на мобильном и десктопе",
  async ({ page }) => {
    for (const size of [
      { width: 390, height: 844 },
      { width: 1280, height: 800 },
    ]) {
      await page.setViewportSize(size);
      await page.reload({ waitUntil: "domcontentloaded" });
      // Desktop and mobile detail components both mount; only one is visible.
      const card = page
        .locator('[data-testid="grammar-how-to-form"]:visible')
        .first();
      await expect(card).toBeVisible({ timeout: 15_000 });

      const geometry = await card.evaluate((node) => {
        const wrapper = node.querySelector<HTMLElement>(
          ".markdown-table-scroll > div",
        );
        const table = node.querySelector("table");
        if (!wrapper || !table) return null;
        const range = document.createRange();
        let splitWords = 0;
        const smallKanaStarts: string[] = [];
        const smallKana =
          /^[ぁぃぅぇぉっゃゅょゎゐゑーァィゥェォッャュョヮー]$/u;
        for (const cell of node.querySelectorAll("td, th")) {
          const walker = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT, {
            acceptNode: (text) =>
              /^(RT|RP)$/.test(text.parentElement?.tagName ?? "")
                ? NodeFilter.FILTER_REJECT
                : NodeFilter.FILTER_ACCEPT,
          });
          while (walker.nextNode()) {
            const textNode = walker.currentNode;
            const text = textNode.textContent ?? "";
            for (const match of text.matchAll(/[А-Яа-яЁё]{3,}/g)) {
              const start = match.index ?? 0;
              range.setStart(textNode, start);
              range.setEnd(textNode, start + match[0].length);
              const lines = new Set(
                [...range.getClientRects()].map((rect) => Math.round(rect.top)),
              );
              if (lines.size > 1) splitWords++;
            }
            // First glyph of every visual line: a small kana after a space is a
            // token, not a broken kinsoku chain.
            const glyphs: Array<{
              ch: string;
              top: number;
              left: number;
              previous: string;
            }> = [];
            for (let i = 0; i < text.length; i++) {
              range.setStart(textNode, i);
              range.setEnd(textNode, i + 1);
              const rect = range.getClientRects()[0];
              if (!rect || rect.width === 0 || rect.height === 0) continue;
              glyphs.push({
                ch: text[i] ?? "",
                top: Math.round(rect.top),
                left: rect.left,
                previous: i > 0 ? (text[i - 1] ?? "") : "",
              });
            }
            const byLine = new Map<number, typeof glyphs>();
            for (const glyph of glyphs) {
              const line = byLine.get(glyph.top) ?? [];
              line.push(glyph);
              byLine.set(glyph.top, line);
            }
            for (const line of byLine.values()) {
              const first = line.sort((a, b) => a.left - b.left)[0];
              if (
                first &&
                smallKana.test(first.ch) &&
                !/\s/.test(first.previous)
              ) {
                smallKanaStarts.push(first.ch);
              }
            }
          }
        }
        const style = getComputedStyle(table.querySelector("td, th")!);
        return {
          splitWords,
          smallKanaStarts,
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
      expect(g.splitWords, "русские слова не рвутся").toBe(0);
      expect(
        g.smallKanaStarts,
        "строка не начинается с малой каны внутри цепочки",
      ).toEqual([]);
      expect(g.wordBreak).toBe("normal");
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

When(
  "выбирает фильтр уровня грамматики {string}",
  async ({ page }, level: string) => {
    const testid = `grammar-filter-jlpt-${level.toLowerCase()}`;
    await page.getByTestId(testid).click();
  },
);

Then(
  "отображается только группа грамматики уровня {string}",
  async ({ page }, level: string) => {
    await expect(page.getByTestId(`grammar-grid-${level}`)).toBeVisible({
      timeout: 10_000,
    });
    for (const other of ["N5", "N4", "N3", "N2", "N1", "other"]) {
      if (other !== level) {
        await expect(
          page.getByTestId(`grammar-grid-${other}`),
        ).not.toBeVisible();
      }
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
