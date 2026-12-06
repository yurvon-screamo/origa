import { expect } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { GrammarPage, WordsPage } from "../../pages";

Given(
  "у пользователя есть добавленная грамматическая карточка",
  async ({ page }) => {
    const grammarPage = new GrammarPage(page);
    await grammarPage.goto();
    await expect(grammarPage.grammarPage).toBeVisible({ timeout: 15_000 });
    await grammarPage.openAddModal();
    await grammarPage.selectRule("～ます");
    await grammarPage.addSelectedRules();
    await expect(grammarPage.grammarGrid).toBeVisible({ timeout: 30_000 });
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

When("нажимает кнопку практики", async ({ page }) => {
  // On desktop the practice session is rendered inline (no tabs to click);
  // on mobile it lives behind the "practice" tab. Pick whichever applies.
  const practiceTab = page.getByTestId("grammar-detail-tabs-practice");
  if (await practiceTab.isVisible().catch(() => false)) {
    await practiceTab.click();
  }
  await expect(
    page
      .getByTestId("grammar-practice-progress")
      .or(page.getByTestId("grammar-practice-complete"))
      .or(page.getByTestId("grammar-practice-no-words")),
  ).toBeVisible({ timeout: 15_000 });
});

Then("отображается сессия практики с вопросами", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-progress")).toBeVisible({
    timeout: 15_000,
  });
});

Then("отображается вопрос практики", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-progress")).toBeVisible({
    timeout: 15_000,
  });
});

Then("отображаются варианты ответа практики", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-option-0")).toBeVisible({
    timeout: 10_000,
  });
});

When("даёт неверный ответ в сессии практики", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  const first = grammarPage.practiceOptions[0];
  // The generator draws the correct index from entropy; one preset
  // question gives a wrong answer with probability 3/4. Cycles through
  // «Ответ → Следующий → Ещё раз» give each round a fresh draw.
  const MAX_ROUNDS = 30;
  for (let round = 0; round < MAX_ROUNDS; round += 1) {
    await expect(first).toBeVisible({ timeout: 10_000 });
    await first.click();
    await expect(grammarPage.practiceNextBtn).toBeVisible({ timeout: 10_000 });
    const classes = (await first.getAttribute("class")) ?? "";
    if (classes.includes("quiz-option-wrong")) return;
    await grammarPage.practiceNextBtn.click();
    await expect(grammarPage.practiceComplete).toBeVisible({
      timeout: 10_000,
    });
    await grammarPage.practiceAgainBtn.click();
    await expect(grammarPage.practiceProgress).toBeVisible({
      timeout: 10_000,
    });
  }
  throw new Error("a wrong answer never appeared within 30 practice rounds");
});

Then(
  "каждая кнопка ответа создаёт контекст для знака вердикта",
  async ({ page }) => {
    const options = page.getByTestId(/^grammar-practice-option-/);
    await expect(options).toHaveCount(4, { timeout: 10_000 });
    // ✓/✕ are absolutely positioned ::after badges. Without a
    // positioning context on the clicked button both badges land on
    // the section card corner and overlap (uwuwu#1939).
    await expect
      .poll(
        async () =>
          options.evaluateAll((elements) =>
            elements.every(
              (element) => getComputedStyle(element).position === "relative",
            ),
          ),
        { timeout: 10_000 },
      )
      .toBe(true);
  },
);

Then("знаки вердикта соответствуют классу каждой опции", async ({ page }) => {
  const options = page.getByTestId(/^grammar-practice-option-/);
  await expect(options).toHaveCount(4, { timeout: 10_000 });
  const badges = await options.evaluateAll((elements) =>
    elements.map((element) => ({
      classes: element.className,
      content: getComputedStyle(element, "::after").content,
    })),
  );
  const byClass = (name: string) =>
    badges.filter((badge) => badge.classes.includes(name));

  // The When-step guarantees a wrong answer: the selected button owns
  // the cross, the revealed option keeps the check, the two distractors
  // stay unmarked. The badge is the ::after of its own button.
  expect(
    byClass("quiz-option-wrong"),
    "one selected wrong option",
  ).toHaveLength(1);
  expect(
    byClass("quiz-option-correct"),
    "one revealed correct option",
  ).toHaveLength(1);
  expect(byClass("quiz-option-dimmed"), "two dimmed distractors").toHaveLength(
    2,
  );
  expect(byClass("quiz-option-wrong")[0].content).toContain("✕");
  expect(byClass("quiz-option-wrong")[0].content).not.toContain("✓");
  expect(byClass("quiz-option-correct")[0].content).toContain("✓");
  expect(byClass("quiz-option-correct")[0].content).not.toContain("✕");
  for (const dimmed of byClass("quiz-option-dimmed")) {
    expect(dimmed.content).toBe("none");
  }
});

When("отвечает на все вопросы практики", async ({ page }) => {
  // Each question: pick the first option, then advance via Next. After an
  // option is clicked the practice session locks all options (pointer-
  // events-none) and surfaces the Next button, so the loop has to prefer
  // Next over re-clicking an option. On the last question Next sets
  // is_completed and the completion screen replaces the question card.
  // Upper bound is QUESTION_COUNT (20 in Rust) + buffer for retries.
  const MAX_ANSWER_ITERATIONS = 30;
  for (let i = 0; i < MAX_ANSWER_ITERATIONS; i++) {
    const complete = page.getByTestId("grammar-practice-complete");
    if (await complete.isVisible({ timeout: 1_000 }).catch(() => false)) break;

    const nextBtn = page.getByTestId("grammar-practice-next-btn");
    if (await nextBtn.isVisible({ timeout: 500 }).catch(() => false)) {
      await nextBtn.click();
      continue;
    }

    const option = page.getByTestId("grammar-practice-option-0");
    if (await option.isVisible({ timeout: 2_000 }).catch(() => false)) {
      const klass = (await option.getAttribute("class")) ?? "";
      if (!klass.includes("pointer-events-none")) {
        await option.click();
        continue;
      }
    }
    // Сессия блокирует опции сразу после ответа и показывает кнопку
    // «Далее». Ждём состояния, а не фиксированной паузы: таймаут
    // здесь — явный провал шага (раньше цикл молча крутился и падал
    // позже, в Then, с невнятным сообщением).
    await expect
      .poll(
        async () => {
          if (await complete.isVisible().catch(() => false)) return true;
          if (await nextBtn.isVisible().catch(() => false)) return true;
          const classes = await option
            .getAttribute("class", { timeout: 1_000 })
            .catch(() => null);
          // No option at all is not "the option is unlocked" —
          // keep waiting for the session to move on.
          if (classes === null) return false;
          return !classes.includes("pointer-events-none");
        },
        { timeout: 10_000 },
      )
      .toBe(true);
  }
});

Then("отображается завершение практики", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-complete")).toBeVisible({
    timeout: 15_000,
  });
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
