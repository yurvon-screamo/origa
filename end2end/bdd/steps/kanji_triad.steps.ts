import { expect, type Locator, type Page } from "@playwright/test";

import { Given, When, Then } from "../fixtures";
import { KanjiPage, LessonPage } from "../../pages";
import { LessonTriadPage } from "../../pages/lesson-triad.page";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";

/**
 * The kanji triad (uwuwu #3447): a kanji review is three steps in a row —
 * the meaning quiz with look-alike options, the word-reading step and the
 * component constructor — under one FSRS rating. The kanji 語 is the
 * fixture: two constructor zones (言, 吾), one popular word (言語) whose
 * second kanji 言 is not in the deck and so keeps its furigana.
 */

const CARD_ACTION_TIMEOUT = 10_000;

const KANJI = "語";
const WORD = "言語";
const LESSON_SEED = 5;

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

async function studyCards(page: Page): Promise<StoredStudyCards> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: StoredStudyCards };
  };
  return user.knowledge_set?.study_cards ?? {};
}

Given("у пользователя кандзи «語» ждёт повторения", async ({ page }) => {
  // The card is created the way a user creates it: through the add
  // drawer. Its memory is then set to a review that fell due yesterday,
  // so the lesson build deals the kanji review.
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.goto();
  await kanjiPage.addBtn.click();
  await expect(kanjiPage.drawer).toBeVisible({ timeout: 10_000 });
  await kanjiPage.selectKanji(KANJI);
  await kanjiPage.drawerAddBtn.click();
  await expect(kanjiPage.drawer).not.toBeVisible({ timeout: 30_000 });

  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: StoredStudyCards };
  };
  const cards = user.knowledge_set?.study_cards ?? {};
  const [id, kanjiCard] =
    Object.entries(cards).find(([, card]) => card.card?.Kanji) ?? [];
  if (!id || !kanjiCard)
    throw new Error("the added kanji card is missing in storage");
  expect(kanjiCard.card?.Kanji?.kanji?.text).toBe(KANJI);
  user.knowledge_set!.study_cards = {
    [id]: {
      ...kanjiCard,
      memory_history: {
        current_state: {
          stability: { value: 3.0 },
          difficulty: { value: 5.0 },
          next_review_date: iso(Date.now() - day),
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
      },
    },
  };
  await writeStoredUser(page, stored.key, JSON.stringify(user));
});

When("пользователь открывает закреплённую руку кандзи", async ({ page }) => {
  await page.goto(`/lesson?seed=${LESSON_SEED}`);
  const lessonPage = new LessonPage(page);
  await lessonPage.expectLessonVisible();
});

When("доходит до квиза значения кандзи «語»", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  for (let step = 0; step < WALK_BUDGET; step += 1) {
    if (await triad.kanjiQuizGlyph.isVisible().catch(() => false)) {
      await expect(triad.kanjiQuizGlyph).toHaveText(KANJI, {
        timeout: 10_000,
      });
      return;
    }
    await passUnrelatedCard(page);
  }
  throw new Error(
    `the meaning quiz of ${KANJI} was not dealt within ${WALK_BUDGET} cards`,
  );
});

/** Answers whatever non-triad card is on screen and advances past it. */
async function passUnrelatedCard(page: Page): Promise<void> {
  const lessonPage = new LessonPage(page);
  const triad = new LessonTriadPage(page);
  await page.waitForTimeout(700);
  if (await lessonPage.completeScreen.isVisible().catch(() => false)) {
    throw new Error("the lesson ended before the kanji review");
  }
  const phrase = triad.phraseUnderstoodBtn;
  if (await phrase.isVisible().catch(() => false)) {
    await phrase.click({ timeout: 5_000 });
    return;
  }
  if (await lessonPage.showAnswerBtn.isVisible().catch(() => false)) {
    await lessonPage.showAnswer();
  }
  const next = lessonPage.lessonCardNextBtn;
  if (await next.isVisible().catch(() => false)) {
    await next.click({ timeout: 5_000 });
  }
  const again = lessonPage.ratingAgain;
  if (await again.isVisible().catch(() => false)) {
    await again.click({ timeout: 5_000 });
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
    await expect(triad.kanjiContrastTarget).toHaveText(KANJI);
    await expect(triad.kanjiContrastChosen).not.toHaveText(KANJI);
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

Then("показан конструктор кандзи с двумя зонами", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  await expect(triad.constructorBank).toBeVisible();
  await expect(triad.constructorBank).toContainText("言");
  await expect(triad.constructorBank).toContainText("吾");
  expect(await zoneLocators(triad)).toHaveLength(2);
  expect(await triad.constructorZoneTexts()).toEqual(["", ""]);
});

When("пользователь проверяет пустой конструктор", async ({ page }) => {
  const triad = new LessonTriadPage(page);
  await triad.constructorCheckBtn.click({
    timeout: CARD_ACTION_TIMEOUT,
  });
  await expect(triad.constructorError).toBeVisible();
});

Then(
  "первая зона конструктора показывает верный компонент «言»",
  async ({ page }) => {
    const [first] = await zoneLocators(new LessonTriadPage(page));
    await expect(first).toContainText("言");
  },
);

Then(
  "вторая зона конструктора показывает верный компонент «吾»",
  async ({ page }) => {
    const [, second] = await zoneLocators(new LessonTriadPage(page));
    await expect(second).toContainText("吾");
  },
);

Then("показана кнопка «Далее» без кнопок оценки", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonCardNextBtn).toBeVisible();
  await expect(lessonPage.ratingAgain).toBeHidden();
  await expect(lessonPage.ratingGood).toBeHidden();
});

When(
  "собирает кандзи в конструкторе: «言» в зону 1 и «吾» в зону 2",
  async ({ page }) => {
    const triad = new LessonTriadPage(page);
    const [first, second] = await zoneLocators(triad);
    await first.click({ timeout: CARD_ACTION_TIMEOUT });
    await triad.constructorTile("言").click({ timeout: CARD_ACTION_TIMEOUT });
    await second.click({ timeout: CARD_ACTION_TIMEOUT });
    await triad.constructorTile("吾").click({ timeout: CARD_ACTION_TIMEOUT });
    expect(await triad.constructorZoneTexts()).toEqual(["言", "吾"]);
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
