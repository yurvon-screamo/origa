import path from "path";
import { end2endRoot } from "../../helpers/paths";
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { WordsPage } from "../../pages";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";

Given("у пользователя есть добавленное слово", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.goto();
  await wordsPage.expectWordsVisible();
  await wordsPage.openAddModal();
  await wordsPage.enterText("私は本を読みます");
  await wordsPage.analyzeText();
  await wordsPage.selectFirstWord();
  await wordsPage.addSelectedWords();
  await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
});

When("пользователь открывает страницу слов", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.goto();
  await wordsPage.expectWordsVisible();
});

When("вводит текст {string} для анализа", async ({ page }, text: string) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.openAddModal();
  await wordsPage.enterText(text);
  await wordsPage.analyzeText();
});

When("вводит нераспознаваемый текст для анализа", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.openAddModal();
  // Latin punctuation only — lindera tokenizes Japanese; this yields 0
  // AnalyzedWords and triggers the "no words found" notice in Input stage.
  await wordsPage.enterText(",,, ... !!!");
  await wordsPage.analyzeTextNoResults();
});

Then(
  "отображается сообщение об отсутствии найденных слов",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await expect(wordsPage.noResultsFeedback).toBeVisible();
  },
);

Then("результатов анализа одна строка", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.expectSingleAnalyzedWord();
});

/**
 * Семья «основа + い-форма» в одном вводе (uwuwu#1865): счётчик превью
 * считает её одной новой карточкой, основа помечена дублем и не выбирается —
 * заводится канон.
 */
Then(
  "в превью одна новая карточка, а основа помечена дублем",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    // The counter noun is pluralized on master (#1119): "1 слово (1 новое)"
    // for a single card, the older invariant form stays accepted too.
    await expect(page.getByTestId("words-drawer-preview")).toHaveText(
      /Найдено 1 слов(?:о|а)? \(1 нов(?:ое|ых)\)/,
    );
    await expect(wordsPage.analyzedWordItems).toHaveCount(2);
    const baseRow = wordsPage.analyzedWordItems
      .filter({ has: page.getByTestId("analyzed-duplicate-badge") })
      .first();
    const iformRow = wordsPage.analyzedWordItems
      .filter({ hasNot: page.getByTestId("analyzed-duplicate-badge") })
      .first();
    await expect(baseRow).toContainText(
      "Другая форма этого слова уже есть во вводе",
    );
    await expect(iformRow).toContainText("Новое слово");
    await expect(baseRow.locator('input[type="checkbox"]')).not.toBeChecked();
    await expect(iformRow.locator('input[type="checkbox"]')).toBeChecked();
  },
);

Then(
  "среди результатов анализа есть слово {string}",
  async ({ page }, word: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectAnalyzedWordsContain(word);
  },
);

When("выбирает первое слово из результатов", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.selectFirstWord();
});

When("подтверждает добавление выбранных слов", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.addSelectedWords();
});

When("отменяет добавление", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.cancelAddModal();
  await expect(wordsPage.drawer).not.toBeVisible();
});

When("пользователь удаляет первое слово", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.deleteCardByIndex(0);
});

When("пользователь отменяет удаление первого слова", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  const countBefore = await wordsPage.getCardCount();
  await wordsPage.cancelDeleteCardByIndex(0);
  expect(await wordsPage.getCardCount()).toBe(countBefore);
});

Then("слово отображается в сетке слов", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  await expect(wordsPage.emptyState).not.toBeVisible();
});

async function expectWordCards(page: Page, count: number): Promise<void> {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  expect(await wordsPage.getCardCount()).toBe(count);
}

Then("в сетке слов одна карточка", async ({ page }) => {
  await expectWordCards(page, 1);
});

Then("после чистки в сетке слов одна карточка", async ({ page }) => {
  await expectWordCards(page, 1);
});

Then("после чистки в сетке слов две карточки", async ({ page }) => {
  await expectWordCards(page, 2);
});

Then("карточка слова — без второй рамки", async ({ page }) => {
  const wordBox = page.getByTestId("words-card-word-link").first();
  await expect(wordBox).toBeVisible();
  // Якорь паттерна «двойная рамка» (задача 20261111125434): одна рамка на
  // карточку — её несёт .word-card; блок слова — контент без собственной
  // рамки и без offset-тени (::after).
  // Tailwind preflight задаёт всем элементам border-style: solid при
  // border-width: 0, поэтому отсутствие рамки проверяем шириной, а не
  // стилем; ::after отсутствует целиком — content: none.
  const styles = await wordBox.evaluate((el) => {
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

Then("отображается пустое состояние", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.emptyState).toBeVisible();
});

Then("страница слов отображается", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.expectWordsVisible();
});

When("пользователь ищет слово {string}", async ({ page }, query: string) => {
  const wordsPage = new WordsPage(page);
  // Шаг-действие: заполнили поиск. Результат проверяет следующий Then
  // (пустое состояние с авто-ретраем) — фиксированная пауза ничего
  // не гарантировала.
  await wordsPage.searchInput.fill(query);
});

Then("сетка слов пуста", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.emptyState).toBeVisible({ timeout: 10_000 });
});

When("выбирает фильтр слов {string}", async ({ page }, filter: string) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.selectFilter(filter as never);
});

When("пользователь отмечает первое слово как известное", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.markCardAsKnownByIndex(0);
});

When("открывает модальное окно добавления слов", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.openAddModal();
});

Then(
  "подсказка японского примера набрана без верхнего регистра и скрывается при фокусе",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.expectHintPlaceholder();
  },
);

Then("отображается вкладка Anki", async ({ page }) => {
  await expect(
    page.getByTestId("drawer-tab-anki").or(page.getByText("Anki")),
  ).toBeVisible({ timeout: 10_000 });
});

When("нажимает кнопку перехода к наборам", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.clickSets();
});

When(
  "пользователь нажимает кнопку добавления в пустом состоянии",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.clickEmptyAddButton();
  },
);

Then("окно добавления открыто из пустого состояния", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.drawer).toBeVisible({ timeout: 5000 });
});

When(
  "пользователь нажимает кнопку подборок в пустом состоянии",
  async ({ page }) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.clickEmptySetsButton();
  },
);

Then("страница наборов отображается", async ({ page }) => {
  await expect(page.getByTestId("sets-page")).toBeVisible({ timeout: 15_000 });
});

When("нажимает кнопку возврата на главную", async ({ page }) => {
  await page.goto("/home");
  await page.waitForURL(/\/home$/, { timeout: 10_000 });
});

When("переключает на вкладку Anki", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.switchToAnkiTab();
});

Then("отображается зона перетаскивания файлов Anki", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.ankiDropZone).toBeVisible({ timeout: 10_000 });
});

When("загружает неверный файл Anki", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.ankiFileInput.setInputFiles({
    name: "invalid.txt",
    mimeType: "text/plain",
    buffer: Buffer.from("not an anki file"),
  });
});

Then("отображается ошибка импорта Anki", async ({ page }) => {
  await expect(page.getByTestId(/anki.*error|error.*anki/)).toBeVisible({
    timeout: 15_000,
  });
});

When("загружает валидный Anki файл", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.uploadAnkiFile(
    path.resolve(end2endRoot, "fixtures/sample.apkg"),
  );

  // Anki import is a multi-stage flow inside one user action:
  //   1. .apkg upload → field-mapping stage
  //   2. user picks the "Expression" column as the word source
  //   3. preview of cards to import
  //   4. confirm import → drawer closes, cards land on the words page
  await expect(wordsPage.ankiFieldWord).toBeVisible({ timeout: 30_000 });
  await wordsPage.ankiFieldWord.click();
  await page.getByTestId("anki-import-field-word-option-Expression").click();

  await wordsPage.ankiNextBtn.click();
  await expect(wordsPage.ankiCardCount).toBeVisible({ timeout: 30_000 });

  await wordsPage.ankiImportBtn.click();
  await expect(wordsPage.drawer).not.toBeVisible({ timeout: 30_000 });
});

When("переключает на вкладку изображения", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.switchToImageTab();
});

When("загружает изображение для распознавания", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.uploadImageFile(
    path.resolve(end2endRoot, "../origa/src/ocr/ocr_example.jpg"),
  );
  // OCR pulls ML models on first run (~50 MB), then recognizes text and
  // auto-analyzes it. Completion is signaled by the first result row, not
  // the localized "Найдено …" line, so the step cannot hang on a locale
  // change (playwright.config pins ru-RU today; uwuwu#2171).
  await wordsPage.waitForAnalysisComplete(600_000);
  // Pick the first recognized word and add it.
  await wordsPage.selectFirstWord();
  await wordsPage.addSelectedWords();
});

When("переключает на вкладку аудио", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.switchToAudioTab();
});

When("загружает аудио для транскрипции", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.uploadAudioFile(
    path.resolve(end2endRoot, "fixtures/standard_sample1.wav"),
  );
  // Whisper model is pulled on first run (~75 MB), then audio is transcribed
  // and the resulting text is auto-analyzed. Same locale-neutral completion
  // signal as the OCR step (uwuwu#2171).
  await wordsPage.waitForAnalysisComplete(600_000);
  await wordsPage.selectFirstWord();
  await wordsPage.addSelectedWords();
});

Given(
  "у пользователя есть добавленное слово {string}",
  async ({ page }, word: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    await wordsPage.openAddModal();
    await wordsPage.enterText(word);
    await wordsPage.analyzeText();
    await wordsPage.selectFirstWord();
    await wordsPage.addSelectedWords();
    await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  },
);

Then("слово {string} отображается в сетке", async ({ page }, word: string) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.cardMatchingWord(word).first()).toBeVisible({
    timeout: 10_000,
  });
});

// Historical deck: these four surfaces are one word by the checked table,
// but `create_card` no longer lets them be added through the UI. Seed the
// stored user directly — the same shape an older client wrote to IndexedDB.
const HISTORICAL_FORMS = [
  {
    id: "01JCA000000000000000000001",
    word: "たべました",
    reps: 2,
    stability: 3.0,
  },
  { id: "01JCA000000000000000000002", word: "たべる", reps: 3, stability: 4.0 },
  {
    id: "01JCA000000000000000000003",
    word: "食べました",
    reps: 4,
    stability: 5.0,
  },
  // The canonical card is deliberately the weakest: the merged memory must
  // come from the losers, not from the winner's own state.
  { id: "01JCA000000000000000000004", word: "食べる", reps: 1, stability: 2.0 },
];

interface StoredCard {
  card?: { Vocabulary?: { word?: { text?: string } } };
  memory_history?: {
    reps?: number;
    current_state?: { stability?: { value?: number } };
  };
}

function persistedCards(userJson: string): StoredCard[] {
  const user = JSON.parse(userJson) as {
    knowledge_set?: { study_cards?: Record<string, StoredCard> };
  };
  return Object.values(user.knowledge_set?.study_cards ?? {});
}

type HistoricalForm = (typeof HISTORICAL_FORMS)[number];

/** Wait for the background startup cleanup before asserting the UI. */
async function seedHistoricalDeck(
  page: Page,
  forms: HistoricalForm[],
  expectedSurvivors: number,
): Promise<void> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    updated_at?: string;
    knowledge_set?: { study_cards?: Record<string, unknown> };
  };
  const cards = ((user.knowledge_set ??= { study_cards: {} }).study_cards ??=
    {});
  const futureDate = new Date(Date.now() + 60 * 24 * 60 * 60 * 1000)
    .toISOString()
    .replace(/\.\d{3}Z$/, "Z");
  for (const form of forms) {
    // The later the review, the later the state the cleanup must preserve.
    const reviewedAt = new Date(
      Date.now() - (5 - form.reps) * 24 * 60 * 60 * 1000,
    )
      .toISOString()
      .replace(/\.\d{3}Z$/, "Z");
    cards[form.id] = {
      card_id: form.id,
      card: {
        Vocabulary: {
          word: { text: form.word },
          reverse_side: { text: "есть" },
          pos: null,
          tokens: null,
        },
      },
      memory_history: {
        current_state: {
          stability: { value: form.stability },
          difficulty: { value: 5.0 },
          next_review_date: futureDate,
          card_state: "Review",
        },
        reps: form.reps,
        lapses: 0,
        easy_count: 0,
        good_count: form.reps,
        last_review_date: reviewedAt,
        last_rating: "Good",
        consecutive_again: 0,
        ghost: null,
        marked_known_at: null,
      },
      is_favorite: false,
      perfect_streak_since_known: 0,
      favorite_changed_at: null,
    };
  }
  // Keep the local write newer than the server row so the mount merge
  // cannot discard the seeded deck.
  user.updated_at = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  // Reload restarts the startup scan and cleanup, exactly as a user
  // updating to the fixed build would see on the next launch. The app logs
  // the merge; wait for that event instead of guessing at startup timing.
  const merged =
    expectedSurvivors < forms.length
      ? page.waitForEvent("console", {
          predicate: (msg) => msg.text().includes("Word identity merged"),
          timeout: 120_000,
        })
      : null;
  await page.reload({ waitUntil: "domcontentloaded" });
  if (merged) await merged;
}

Given(
  "в колоде пользователя четыре написания одного слова с разными отзывами",
  async ({ page }) => {
    await seedHistoricalDeck(page, HISTORICAL_FORMS, 1);
  },
);

// Историческая пара «основа + い-форма» (uwuwu#1865): старая сборка писала
// обе карточки. Память сильнее у основы, чтобы перенос памяти был виден.
Given(
  "в колоде пользователя историческая пара {string} и {string} с разными отзывами",
  async ({ page }, base: string, canonical: string) => {
    await seedHistoricalDeck(
      page,
      [
        {
          id: "01JCA000000000000000000011",
          word: base,
          reps: 5,
          stability: 5.0,
        },
        {
          id: "01JCA000000000000000000012",
          word: canonical,
          reps: 1,
          stability: 2.0,
        },
      ],
      1,
    );
  },
);

Then(
  "после старта в сохранённой колоде одна карточка {string} с объединённой памятью",
  async ({ page }, word: string) => {
    await expect
      .poll(
        async () => {
          const stored = await readStoredUser(page).catch(() => null);
          return stored
            ? persistedCards(stored.value).filter(
                (card) => card.card?.Vocabulary,
              ).length
            : -1;
        },
        { timeout: 8_000, message: "first startup must keep the merged deck" },
      )
      .toBe(1);

    const stored = await readStoredUser(page);
    const vocabulary = persistedCards(stored.value).filter(
      (card) => card.card?.Vocabulary,
    );
    expect(vocabulary).toHaveLength(1);
    const card = vocabulary[0];
    expect(card.card?.Vocabulary?.word?.text).toBe(word);
    // The canonical card is the weakest seed; both reps and the newest FSRS
    // state must come from the losing surface.
    expect(card.memory_history?.reps).toBe(5);
    expect(card.memory_history?.current_state?.stability?.value).toBeCloseTo(
      5.0,
      2,
    );
  },
);

Given(
  "в колоде пользователя независимые статьи {string} и {string}",
  async ({ page }, left: string, right: string) => {
    await seedHistoricalDeck(
      page,
      [
        {
          id: "01JCA000000000000000000001",
          word: left,
          reps: 2,
          stability: 3.0,
        },
        {
          id: "01JCA000000000000000000002",
          word: right,
          reps: 1,
          stability: 2.0,
        },
      ],
      2,
    );
  },
);

Then(
  "после старта в сохранённой колоде одна карточка с объединённой памятью",
  async ({ page }) => {
    // Check BEFORE another page load can run the cleanup a second time:
    // the first startup must leave a single canonical card in storage.
    await expect
      .poll(
        async () => {
          const stored = await readStoredUser(page).catch(() => null);
          return stored
            ? persistedCards(stored.value).filter(
                (card) => card.card?.Vocabulary,
              ).length
            : -1;
        },
        { timeout: 8_000, message: "first startup must keep the merged deck" },
      )
      .toBe(1);

    const stored = await readStoredUser(page);
    const vocabulary = persistedCards(stored.value).filter(
      (card) => card.card?.Vocabulary,
    );
    expect(vocabulary).toHaveLength(1);
    const card = vocabulary[0];
    expect(card.card?.Vocabulary?.word?.text).toBe("食べる");
    // The canonical card is the weakest seed; both reps and the newest FSRS
    // state must come from losing surfaces.
    expect(card.memory_history?.reps).toBe(4);
    expect(card.memory_history?.current_state?.stability?.value).toBeCloseTo(
      5.0,
      2,
    );
  },
);
Then("кнопка добавления выбранных слов неактивна", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.drawerAddBtn).toBeDisabled({ timeout: 10_000 });
});

Then("кнопка добавления выбранных слов активна", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.drawerAddBtn).toBeEnabled({ timeout: 10_000 });
});

Then("все строки результатов отображаются без галочек", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await wordsPage.expectAnalyzedWordsUnchecked();
});

Then("число карточек слов равно {int}", async ({ page }, expected: number) => {
  await expectWordCards(page, expected);
});
