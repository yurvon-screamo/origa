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

/** The wire shape of the stored user record: a serde contract of the
 * `origa` domain (`Card::Example`, `MemoryHistory`). A serialization
 * change in the domain breaks this seed, not the lesson. */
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
    // The lesson build reads the examples index; a lesson started before
    // the boot finished loading it gets no companion at all. The index
    // response is the readiness signal, and a cached copy would produce
    // no response: drop that one cache entry, reload, and wait for the
    // boot to fetch the index again.
    await page.evaluate(async () => {
      const names = await caches.keys();
      for (const name of names) {
        const cache = await caches.open(name);
        const keys = await cache.keys();
        for (const key of keys) {
          if (key.url.includes("examples/index.json")) {
            await cache.delete(key);
          }
        }
      }
    });
    const indexLoaded = page.waitForResponse(
      (response) =>
        response.url().includes("examples/index.json") && response.ok(),
      { timeout: 120_000 },
    );
    await page.reload({ waitUntil: "domcontentloaded" });
    await indexLoaded;
    await page.waitForURL(/\/home$/, { timeout: 120_000 });
    expect(exampleCardsFor(await readCards(page), WORD)).toHaveLength(0);
  },
);

/** Answer the word card by keys: reveal, then «Понял» (2). The dealt
 * view follows the randomizer and the corpus, so the controls are taken
 * as a family: the standard reveal or the audio-recall one, the FSRS
 * rating buttons or the binary know / don't-know pair. The word is
 * asserted on the card before the rating key — a hand that did not deal
 * the seeded word must fail here, not press keys into an empty page. */
async function rateWordCardByKey(page: Page): Promise<void> {
  await page.getByTestId("lesson-page").waitFor({ timeout: 90_000 });
  const reveal = page
    .getByTestId("lesson-show-answer-btn")
    .or(page.getByTestId("audio-recall-reveal-btn"));
  await expect(reveal.first()).toBeVisible({ timeout: 45_000 });
  await page.keyboard.press("Space");
  await expect(page.getByTestId("lesson-card")).toContainText(WORD, {
    timeout: 60_000,
  });
  // The answer side mounts with its dictionary lookups; a loaded CI
  // runner needs far longer than a local machine here.
  const rating = page
    .getByTestId("lesson-rating-btn-good")
    .or(page.getByTestId("audio-recall-know-btn"))
    .or(page.getByTestId("yesno-yes-btn"));
  await expect(rating.first()).toBeVisible({ timeout: 60_000 });
  await page.keyboard.press("2");
}

When("оценивает карточку слова клавишей «Понял»", async ({ page }) => {
  await rateWordCardByKey(page);
});

/** Open the pinned hand: the view generator deals the word in a random
 * view per build, and a Reversed view presents the translation as the
 * word — no example refs match it and no companion is attached. The
 * seed pins a view where the companion attaches (probed on this seed). */
When("пользователь открывает закреплённую руку примера", async ({ page }) => {
  await page.goto("/lesson?seed=5");
});

When("раскрывает перевод примера-компаньона", async ({ page }) => {
  await page
    .getByTestId("lesson-example-ja")
    .waitFor({ state: "visible", timeout: 45_000 });
  await expect(page.getByTestId("lesson-example-unavailable")).toBeHidden();
  await expect(page.getByTestId("lesson-example-reveal")).toBeVisible();
  await page.getByTestId("lesson-example-reveal").click({ timeout: 10_000 });
  const sentence = page.getByTestId("lesson-example-sentence");
  await expect(sentence).toBeVisible({ timeout: 30_000 });
  await expect(sentence.getByTestId("translator-dict-loading")).toHaveCount(0, {
    timeout: 45_000,
  });
  await expect(
    sentence.locator(".token-word, .token-plain").first(),
  ).toBeVisible({ timeout: 30_000 });
  await expect(page.getByTestId("lesson-example-understood")).toBeEnabled();
});

When("нажимает кнопку «Понял» на примере", async ({ page }) => {
  await page
    .getByTestId("lesson-example-understood")
    .click({ timeout: 10_000 });
  await expect(page.getByTestId("lesson-complete-screen")).toBeVisible({
    timeout: 30_000,
  });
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
});

When("пользователь снова начинает урок", async ({ page }) => {
  // The word is made due again by hand. The example card is pushed a
  // month ahead: its first review can fall due within minutes, and on a
  // slow runner the second lesson would deal that REVIEW next to the
  // word — a legitimate card, not the repeated premiere this scenario
  // is about.
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, StoredCard> };
  };
  const wordState =
    user.knowledge_set?.study_cards?.[WORD_CARD_ID]?.memory_history
      ?.current_state;
  expect(wordState, "the seeded word card keeps its memory state").toBeTruthy();
  wordState!.next_review_date = iso(Date.now() - day);
  const cards = user.knowledge_set?.study_cards ?? {};
  for (const [id, card] of Object.entries(cards)) {
    if (exampleCardsFor({ [id]: card }, WORD).length > 0) {
      const state = card.memory_history?.current_state;
      if (state) state.next_review_date = iso(Date.now() + 30 * day);
    }
  }
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.goto("/lesson?seed=5");
});

Then(
  "пример-компаньон этого слова не показывается повторно",
  async ({ page }) => {
    // The word is dealt again (asserted by its text); it now owns an
    // example card, so no premiere is attached to it and the lesson ends
    // right after the word. Before the fix the same example came back as
    // a companion instead of the completion screen. The gate waits for
    // either outcome, so a slow render of the companion cannot pass as
    // "hidden" merely because it has not mounted yet.
    await rateWordCardByKey(page);
    const example = page.getByTestId("lesson-example-ja");
    const complete = page.getByTestId("lesson-complete-screen");
    await expect(example.or(complete)).toBeVisible({ timeout: 90_000 });
    await expect(complete).toBeVisible();
    await expect(example).toBeHidden();
    expect(exampleCardsFor(await readCards(page), WORD)).toHaveLength(1);
  },
);
