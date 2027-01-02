import { expect, type Locator, type Page } from "@playwright/test";

import { Given, When, Then } from "../fixtures";
import { KanjiPage, LessonPage } from "../../pages";
import { LessonTriadPage } from "../../pages/lesson-triad.page";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";

/**
 * The kanji triad (uwuwu #3481): a kanji review is three steps in a row —
 * the meaning quiz with look-alike options, the word-reading step and the
 * component constructor — under one FSRS rating. The kanji 語 is the
 * fixture: three constructor zones cut from KanjiVG strokes (言, 五, 口),
 * one popular word (言語) whose second kanji 言 is not in the deck and so
 * keeps its furigana.
 */

const CARD_ACTION_TIMEOUT = 10_000;

const KANJI = "語";
const WORD = "言語";
const LESSON_SEED = 5;

/** Elements of the 語 constructor zones, in cutting order. */
const ZONE_ELEMENTS = ["言", "五", "口"];

/** The distractor tile the mixed scenario placed into zone 3. */
let distractorPlaced: string | null = null;

/** Cards the walk may pass before the kanji review. */
const WALK_BUDGET = 30;

const day = 24 * 60 * 60 * 1000;
const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

type StoredCard = {
  card?: { Kanji?: { kanji?: { text?: string } } } & Record<string, unknown>;
  memory_history?: Record<string, unknown> | null;
  [field: string]: unknown;
};

type StoredStudyCards = Record<string, StoredCard>;

type StoredUser = {
  key: string;
  cards: StoredStudyCards;
  user: { knowledge_set?: { study_cards?: StoredStudyCards } };
};

/** The stored user record with its study cards read out. */
async function storedUser(page: Page): Promise<StoredUser> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as StoredUser["user"];
  return {
    key: stored.key,
    cards: user.knowledge_set?.study_cards ?? {},
    user,
  };
}

async function studyCards(page: Page): Promise<StoredStudyCards> {
  return (await storedUser(page)).cards;
}

/** A valid ULID for the seeded vocabulary card of the okurigana scenario. */
const OKURIGANA_WORD_CARD_ID = "01K0000000000000000000000W";
const OKURIGANA_WORD = "語る";
const OKURIGANA_WORD_READING = "かたる";

/** One-review memory history for a seeded card, due at `nextReviewDate`. */
function reviewMemory(nextReviewDate: string): Record<string, unknown> {
  return {
    current_state: {
      stability: { value: 3.0 },
      difficulty: { value: 5.0 },
      next_review_date: nextReviewDate,
      card_state: "Review",
    },
    reps: 1,
    lapses: 0,
    easy_count: 0,
    good_count: 1,
    last_review_date: iso(Date.now() - 2 * day),
    last_rating: "Good",
    consecutive_again: 0,
    ghost: null,
    marked_known_at: null,
  };
}

/** The deck word 語る as a stored vocabulary card (uwuwu #3484). Its
 * review date sits in the future: the card is in the deck for the
 * reading-step generator but is not dealt as a lesson card. */
function okuriganaWordSeed(): Record<string, unknown> {
  return {
    card_id: OKURIGANA_WORD_CARD_ID,
    card: {
      Vocabulary: {
        word: { text: OKURIGANA_WORD },
        reverse_side: null,
      },
    },
    memory_history: reviewMemory(iso(Date.now() + 60 * day)),
    is_favorite: false,
    perfect_streak_since_known: 0,
    favorite_changed_at: null,
  };
}

/** Seeds the due kanji review: the kanji card created through the add
 * drawer with its memory set to a review that fell due yesterday. With
 * `includeOkuriganaWord` the deck word 語る rides in the same single
 * storage write, so the mount merge treats the deck as one write. */
async function seedDueKanji(
  page: Page,
  includeOkuriganaWord = false,
  kanji: string = KANJI,
): Promise<void> {
  // The card is created the way a user creates it: through the add
  // drawer. Its memory is then set to a review that fell due yesterday,
  // so the lesson build deals the kanji review.
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.goto();
  await kanjiPage.addBtn.click();
  await expect(kanjiPage.drawer).toBeVisible({ timeout: 10_000 });
  await kanjiPage.selectKanji(kanji);
  await kanjiPage.drawerAddBtn.click();
  await expect(kanjiPage.drawer).not.toBeVisible({ timeout: 30_000 });

  const { key, cards, user } = await storedUser(page);
  const [id, kanjiCard] =
    Object.entries(cards).find(([, card]) => card.card?.Kanji) ?? [];
  if (!id || !kanjiCard)
    throw new Error("the added kanji card is missing in storage");
  expect(kanjiCard.card?.Kanji?.kanji?.text).toBe(kanji);
  user.knowledge_set!.study_cards = {
    [id]: {
      ...kanjiCard,
      memory_history: reviewMemory(iso(Date.now() - day)),
    },
    ...(includeOkuriganaWord
      ? { [OKURIGANA_WORD_CARD_ID]: okuriganaWordSeed() }
      : {}),
  };
  await writeStoredUser(page, key, JSON.stringify(user));
}

Given("у пользователя кандзи «語» ждёт повторения", async ({ page }) => {
  await seedDueKanji(page);
});

/**
 * uwuwu #3484: the same due kanji plus the deck word 語る (reading
 * かたる, okurigana る) as a vocabulary card, so the reading step picks
 * the deck word.
 */
Given(
  "у пользователя кандзи «語» ждёт повторения и слово «語る» в колоде",
  async ({ page }) => {
    await seedDueKanji(page, true);
  },
);

Then(
  "варианты чтения слова «語る» не содержат склеенного кун-чтения",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect(await triad.headingText()).toBe(OKURIGANA_WORD);
    const labels = await triad.quizOptionTexts();
    expect(labels).toHaveLength(4);
    expect(new Set(labels).size).toBe(4);
    expect(labels).toContain(OKURIGANA_WORD_READING);
    for (const label of labels) {
      expect(label, `option keeps the okurigana る once: ${label}`).toMatch(
        /る$/u,
      );
      expect(label).not.toBe("げんかたる");
      if (label !== OKURIGANA_WORD_READING) {
        // The segment before the okurigana is a reading segment, never
        // the full kun reading かたる glued onto the word (uwuwu #3484).
        expect(label.slice(0, -1)).not.toBe(OKURIGANA_WORD_READING);
      }
    }
  },
);

When("пользователь открывает закреплённую руку кандзи", async ({ page }) => {
  await page.goto(`/lesson?seed=${LESSON_SEED}`);
  const lessonPage = new LessonPage(page);
  await lessonPage.expectLessonVisible();
});

When("доходит до квиза значения кандзи «語»", async ({ page }) => {
  await reachKanjiQuiz(page, KANJI);
});

/** What the current card offers; the lesson content settles before a read. */
type CardState =
  | "complete"
  | "kanji-quiz"
  | "phrase-answer"
  | "reveal"
  | "next"
  | "rate";

/** Seeds one due kanji card of any sign (uwuwu #3481). */
export async function seedDueKanjiFor(
  page: Page,
  kanji: string,
): Promise<void> {
  await seedDueKanji(page, false, kanji);
}

/** Walks the hand until the meaning quiz of `kanji` opens (uwuwu #3481). */
export async function reachKanjiQuiz(page: Page, kanji: string): Promise<void> {
  const triad = new LessonTriadPage(page);
  for (let step = 0; step < WALK_BUDGET; step += 1) {
    const state = await settleOnCardState(page);
    if (state === "complete") {
      throw new Error("the lesson ended before the kanji review");
    }
    if (state === "kanji-quiz") {
      await expect(triad.kanjiQuizGlyph).toHaveText(kanji);
      return;
    }
    await passUnrelatedCard(page, state);
  }
  throw new Error(
    `the meaning quiz of ${kanji} was not dealt within ${WALK_BUDGET} cards`,
  );
}

async function settleOnCardState(page: Page): Promise<CardState> {
  const lessonPage = new LessonPage(page);
  const triad = new LessonTriadPage(page);
  // The controls of a card, in the order a reader meets them.
  const controls: ReadonlyArray<readonly [CardState, Locator]> = [
    ["kanji-quiz", triad.kanjiQuizGlyph],
    ["complete", lessonPage.completeScreen],
    ["phrase-answer", triad.phraseUnderstoodBtn],
    ["rate", lessonPage.ratingAgain],
    ["next", lessonPage.lessonCardNextBtn],
    ["reveal", lessonPage.showAnswerBtn],
  ];
  const read = async (): Promise<CardState | "unsettled"> => {
    for (const [state, locator] of controls) {
      if (await locator.isVisible().catch(() => false)) return state;
    }
    return "unsettled";
  };
  let state = await read();
  if (state === "unsettled") {
    // A card transition has no marker of its own: the next control of
    // the card is the observable end of the transition.
    await expect
      .poll(read, { timeout: 30_000, message: "no card control appeared" })
      .not.toBe("unsettled");
    state = await read();
  }
  return state as CardState;
}

/** Answers the non-triad card on screen and advances past it. */
async function passUnrelatedCard(page: Page, state: CardState): Promise<void> {
  const lessonPage = new LessonPage(page);
  const triad = new LessonTriadPage(page);
  switch (state) {
    case "phrase-answer":
      await triad.phraseUnderstoodBtn.click({ timeout: 5_000 });
      return;
    case "reveal":
      await lessonPage.showAnswer();
      await lessonPage.rate("again");
      return;
    case "next":
      await lessonPage.clickNextCard();
      return;
    case "rate":
      await lessonPage.rate("again");
      return;
    default:
      throw new Error(`nothing to pass on a card in state ${state}`);
  }
}

Then(
  "в квизе четыре разных варианта и среди них есть {string}",
  async ({ page }, text: string) => {
    const triad = new LessonTriadPage(page);
    const labels = await triad.quizOptionTexts();
    expect(labels).toHaveLength(4);
    expect(new Set(labels).size).toBe(4);
    expect(labels).toContain(text);
  },
);

When(
  "пользователь выбирает в квизе вариант {string}",
  async ({ page }, text: string) => {
    const triad = new LessonTriadPage(page);
    const option = await triad.quizOptionWithText(text);
    expect(option, `no quiz option is labelled «${text}»`).not.toBeNull();
    await option!.click({ timeout: CARD_ACTION_TIMEOUT });
  },
);

When("пользователь выбирает в квизе неверный вариант", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  const labels = await triad.quizOptionTexts();
  // The meaning step shows the kanji; the reading step shows the word.
  const correct =
    (await triad.kanjiQuizGlyph.count()) > 0 ? MEANING : WORD_READING;
  expect(labels).toContain(correct);
  await triad.pickWrongQuizOption(correct);
});

const MEANING = "разговаривать";
const WORD_READING = "げんご";

Then(
  "пара контраста называет изучаемый «語» и другого выбранного соседа",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect(triad.kanjiContrast).toBeVisible();
    // Each side of the pair names its kanji and the components that
    // tell it apart from the other (US-2).
    await expect(triad.kanjiContrastTarget).toContainText(KANJI);
    await expect(triad.kanjiContrastChosen).not.toContainText(KANJI);
    // The components sit in unmarked rows under each kanji of the
    // pair; the whole pair is one marked block, read as lines:
    // target kanji, its component row, the separator, the chosen
    // kanji, its component row. Each side must carry its component
    // row — a side without it is exactly the lost US-2 contract.
    const lines = (await triad.kanjiContrast.innerText())
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line !== "");
    const separator = lines.indexOf("·");
    expect(separator, "the pair separates the two kanji").toBeGreaterThan(1);
    expect(
      lines.length - 1,
      "the chosen side carries a component row",
    ).toBeGreaterThan(separator + 1);
  },
);

Then("пара контраста не показана", async ({ page }) => {
  await expect(new LessonTriadPage(page).kanjiContrast).toBeHidden();
});

Then("кнопки оценки скрыты", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.ratingAgain).toBeHidden();
  await expect(lessonPage.ratingGood).toBeHidden();
});

Then("ошибки чтения не показана", async ({ page }) => {
  await expect(new LessonTriadPage(page).kanjiReadingError).toBeHidden();
});

When("пользователь переходит к следующему шагу триады", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await lessonPage.clickNextCard();
});

Then(
  "показано слово «言語» с фуриганой «ゲン» над «言» и без фуриганы над «語»",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect(await triad.headingText()).toBe(WORD);
    expect(await triad.headingRubies()).toEqual([
      { base: "言", reading: "ゲン" },
    ]);
  },
);

Then(
  "ошибка чтения называет слово «言語», а над «語» открыто чтение «ゴ»",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect(triad.kanjiReadingError).toContainText(WORD);
    const rubies = await triad.headingRubies();
    expect(rubies).toEqual([
      { base: "言", reading: "ゲン" },
      { base: "語", reading: "ゴ" },
    ]);
  },
);

Then("показан конструктор кандзи с тремя зонами", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  await expect(triad.constructorBank).toBeVisible();
  expect(await triad.constructorZoneElements()).toEqual(ZONE_ELEMENTS);
  expect(await triad.constructorTileElements()).toEqual(
    expect.arrayContaining(ZONE_ELEMENTS),
  );
  expect(await triad.constructorZonesPlaced()).toEqual([false, false, false]);
  expect(await triad.constructorStrokeCount()).toBe(0);
  // The zones sit where the tiles sit inside 語: 言 on the left, 五
  // above 口 on the right.
  const frames = await triad.constructorZones.evaluateAll((zones) =>
    zones.map((zone) => {
      const element = zone as HTMLElement;
      return {
        left: parseFloat(element.style.left),
        top: parseFloat(element.style.top),
        width: parseFloat(element.style.width),
        height: parseFloat(element.style.height),
      };
    }),
  );
  expect(frames[0].left + frames[0].width).toBeLessThanOrEqual(
    frames[1].left + 5,
  );
  expect(frames[1].top + frames[1].height).toBeLessThanOrEqual(
    frames[2].top + 5,
  );
});

When("пользователь проверяет пустой конструктор", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  await triad.constructorCheckBtn.click({
    timeout: CARD_ACTION_TIMEOUT,
  });
  await expect(triad.constructorError).toHaveText("✗ ? + ? + ?");
});

Then(
  "все зоны конструктора отмечены неверными и холст показывает верные плитки",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    expect(await triad.constructorZoneStates()).toEqual([
      "wrong",
      "wrong",
      "wrong",
    ]);
    expect(await triad.constructorStrokeCount()).toBeGreaterThan(0);
  },
);

Then("показана кнопка «Далее» без кнопок оценки", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonCardNextBtn).toBeVisible();
  await expect(lessonPage.ratingAgain).toBeHidden();
  await expect(lessonPage.ratingGood).toBeHidden();
});

When(
  "собирает кандзи в конструкторе: «言» в зону 1, «五» в зону 2 и «口» в зону 3",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    for (const [index, element] of ZONE_ELEMENTS.entries()) {
      const zone = (await zoneLocators(triad))[index];
      await zone!.click({ timeout: CARD_ACTION_TIMEOUT });
      await triad
        .constructorTile(element)
        .click({ timeout: CARD_ACTION_TIMEOUT });
    }
    expect(await triad.constructorZonesPlaced()).toEqual([true, true, true]);
    expect(await triad.constructorStrokeCount()).toBeGreaterThan(0);
  },
);

When("проверяет конструктор", async ({ page }) => {
  await new LessonTriadPage(page).constructorCheckBtn.click({
    timeout: CARD_ACTION_TIMEOUT,
  });
});

Then("показаны кнопки оценки «Again» и «Good»", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.ratingAgain).toBeVisible();
  await expect(lessonPage.ratingGood).toBeVisible();
});

Then("кнопка «Далее» скрыта", async ({ page }) => {
  await expect(new LessonPage(page).lessonCardNextBtn).toBeHidden();
});

Then(
  "повторение кандзи оценено как {string}",
  async ({ page }, rating: string) => {
    // The rating reaches the stored memory through the sync roundtrip;
    // the stored record is the observable end of it.
    await expect
      .poll(
        async () => {
          const kanjiCard = Object.values(await studyCards(page)).find(
            (card) => card.card?.Kanji,
          );
          const memory = kanjiCard?.memory_history as
            | { last_rating?: string }
            | undefined;
          return memory?.last_rating;
        },
        {
          timeout: 30_000,
          message: `the kanji review was not rated ${rating}`,
        },
      )
      .toBe(rating);
  },
);

When(
  "собирает кандзи в конструкторе верно, кроме дистрактора в зоне 3",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    const distractor = await triad.constructorDistractor();
    expect(distractor, "the bank holds a named distractor").not.toBeNull();
    const [first, second, third] = await zoneLocators(triad);
    await first!.click({ timeout: CARD_ACTION_TIMEOUT });
    await triad.constructorTile("言").click({ timeout: CARD_ACTION_TIMEOUT });
    await second!.click({ timeout: CARD_ACTION_TIMEOUT });
    await triad.constructorTile("五").click({ timeout: CARD_ACTION_TIMEOUT });
    await third!.click({ timeout: CARD_ACTION_TIMEOUT });
    await triad
      .constructorTile(distractor!)
      .click({ timeout: CARD_ACTION_TIMEOUT });
    expect(await triad.constructorZonesPlaced()).toEqual([true, true, true]);
    distractorPlaced = distractor;
  },
);

Then(
  "первые две зоны конструктора отмечены верными, третья неверной",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    expect(await triad.constructorZoneStates()).toEqual([
      "correct",
      "correct",
      "wrong",
    ]);
    // The canvas shows the right tiles of every zone.
    expect(await triad.constructorStrokeCount()).toBeGreaterThan(0);
  },
);

Then(
  "строка ошибки конструктора называет раскладку ученика",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    await expect(triad.constructorError).toHaveText(
      `✗ 言 + 五 + ${distractorPlaced}`,
    );
  },
);

Then("строка ошибки конструктора не показана", async ({ page }) => {
  await expect(new LessonTriadPage(page).constructorError).toBeHidden();
});

When("пользователь оценивает ответ кнопкой «Good»", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await lessonPage.rate("good");
});

Then("конструктор кандзи скрыт", async ({ page }) => {
  await expect(new LessonTriadPage(page).constructorBank).toBeHidden();
});

Then(
  "в хранилище одна карточка кандзи «語» и ни одной карточки слова",
  async ({ page }) => {
    const cards = Object.values(await studyCards(page));
    expect(cards).toHaveLength(1);
    expect(cards[0]?.card?.Kanji?.kanji?.text).toBe(KANJI);
    expect(cards.some((card) => "Vocabulary" in (card.card ?? {}))).toBe(false);
  },
);

/** The constructor zones in their DOM order. */
async function zoneLocators(triad: LessonTriadPage): Promise<Array<Locator>> {
  const count = await triad.constructorZones.count();
  return Array.from({ length: count }, (_, index) =>
    triad.constructorZones.nth(index),
  );
}
