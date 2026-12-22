import { expect, type Page } from "@playwright/test";

import { Given, When, Then } from "../fixtures";
import { ExamplesPage } from "../../pages";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";

/**
 * uwuwu#2992: the answer buttons of the example companion rate the
 * sentence's own example card — the «Примеры» page fills and the
 * premiere is not dealt again in the next lesson.
 */

/** A word the CDN covers with examples (the due-examples preset card). */
const WORD = "彼";

/** A valid ULID for the seeded word card. */
const WORD_CARD_ID = "01K0000000000000000000000W";

const day = 24 * 60 * 60 * 1000;
const iso = (ms: number) =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

/** Optional artifact directory of a manual run (screenshots). */
const shotsDir = () => process.env.LESSON_EXAMPLE_SHOTS_DIR ?? "";

async function shoot(page: Page, name: string): Promise<void> {
  const dir = shotsDir();
  if (!dir) return;
  await page.screenshot({ path: `${dir}/${name}.png` });
}

type StoredCard = {
  card?: { Example?: { word?: string } } & Record<string, unknown>;
  memory_history?: {
    current_state?: Record<string, unknown> | null;
    [field: string]: unknown;
  } | null;
};

type StoredStudyCards = Record<string, StoredCard>;

async function readCards(page: Page): Promise<StoredStudyCards> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: StoredStudyCards };
  };
  return user.knowledge_set?.study_cards ?? {};
}

function exampleCardsFor(
  cards: StoredStudyCards,
  word: string,
): Array<Record<string, unknown>> {
  return Object.values(cards)
    .map((card) => card.card?.Example)
    .filter(
      (example): example is Record<string, unknown> =>
        !!example && example.word === word,
    );
}

Given(
  "у пользователя есть слово в изучении без карточки примера",
  async ({ page }) => {
    // The companion needs a word under study: not new, not known, not
    // hard — an in-progress memory with one review behind it.
    const stored = await readStoredUser(page);
    const user = JSON.parse(stored.value) as {
      knowledge_set?: { study_cards?: StoredStudyCards };
    };
    user.knowledge_set ??= {};
    const seed: Record<string, unknown> = {
      card_id: WORD_CARD_ID,
      card: {
        Vocabulary: { word: { text: WORD }, reverse_side: null },
      },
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
      is_favorite: false,
      perfect_streak_since_known: 0,
      favorite_changed_at: null,
    };
    user.knowledge_set.study_cards = {
      [WORD_CARD_ID]: seed as StoredCard,
    };
    await writeStoredUser(page, stored.key, JSON.stringify(user));
    await page.reload({ waitUntil: "domcontentloaded" });
    await page.waitForURL(/\/home$/, { timeout: 120_000 });
    expect(exampleCardsFor(await readCards(page), WORD)).toHaveLength(0);
  },
);

When("оценивает карточку слова клавишей «Понял»", async ({ page }) => {
  await page.getByTestId("lesson-page").waitFor({ timeout: 90_000 });
  // The word card is dealt first; the companion follows after the gap.
  await page
    .getByTestId("lesson-example-ja")
    .waitFor({ state: "hidden", timeout: 10_000 })
    .catch(() => undefined);
  await page.waitForTimeout(1500);
  await shoot(page, "1-word-card");
  await page.keyboard.press("Space");
  await page.waitForTimeout(800);
  await shoot(page, "2-word-answer");
  await page.keyboard.press("2");
  await page.waitForTimeout(1500);
});

When("раскрывает перевод примера-компаньона", async ({ page }) => {
  await page
    .getByTestId("lesson-example-ja")
    .waitFor({ state: "visible", timeout: 45_000 });
  await expect(page.getByTestId("lesson-example-unavailable")).toBeHidden();
  await page.waitForTimeout(900);
  await shoot(page, "3-example-question");
  await page.getByTestId("lesson-example-reveal").click({ timeout: 10_000 });
  const sentence = page.getByTestId("lesson-example-sentence");
  await expect(sentence).toBeVisible({ timeout: 30_000 });
  await expect(sentence.getByTestId("translator-dict-loading")).toHaveCount(0, {
    timeout: 45_000,
  });
  await expect(
    sentence.locator(".token-word, .token-plain").first(),
  ).toBeVisible({ timeout: 30_000 });
  await page.waitForTimeout(500);
  await shoot(page, "4-example-answer");
});

When("нажимает кнопку «Понял» на примере", async ({ page }) => {
  await page
    .getByTestId("lesson-example-understood")
    .click({ timeout: 10_000 });
  await page.waitForTimeout(2500);
  await shoot(page, "5-after-click");
});

Then("в хранилище появилась карточка примера для слова", async ({ page }) => {
  // The lesson persists the rating through the remote repository; give
  // the write time to land in the local user record.
  await expect
    .poll(async () => exampleCardsFor(await readCards(page), WORD).length, {
      timeout: 30_000,
    })
    .toBe(1);
});

Then("на странице примеров отображается карточка примера", async ({ page }) => {
  const examplesPage = new ExamplesPage(page);
  await examplesPage.goto();
  await expect(examplesPage.cardItem).toHaveCount(1, { timeout: 30_000 });
  await shoot(page, "6-examples-page");
});

When("пользователь снова начинает урок", async ({ page }) => {
  // The word is made due again by hand (an «Again» on the word card
  // ends the hand without the companion — a lesson rule outside this
  // scenario). The next lesson deals the word, and the question is
  // whether a second premiere is attached to it.
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, StoredCard> };
  };
  const state =
    user.knowledge_set?.study_cards?.[WORD_CARD_ID]?.memory_history
      ?.current_state;
  expect(state, "the seeded word card keeps its memory state").toBeTruthy();
  state!.next_review_date = iso(Date.now() - day);
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.goto("/home");
  await page.waitForURL(/\/home$/, { timeout: 120_000 });
  await shoot(page, "7-home-again");
  await page.goto("/lesson");
});

Then(
  "пример-компаньон этого слова не показывается повторно",
  async ({ page }) => {
    // The word is dealt again; it now owns an example card, so no
    // premiere is attached to it. Before the fix the same example came
    // back as a companion right after the word card.
    await page.getByTestId("lesson-page").waitFor({ timeout: 90_000 });
    await page.keyboard.press("Space");
    await page.waitForTimeout(1500);
    await page.keyboard.press("2");
    await page.waitForTimeout(6000);
    await expect(page.getByTestId("lesson-example-ja")).toBeHidden();
    await shoot(page, "8-lesson-again");
    expect(exampleCardsFor(await readCards(page), WORD)).toHaveLength(1);
  },
);
