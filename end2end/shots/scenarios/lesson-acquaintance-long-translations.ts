import { expect, type Page } from "@playwright/test";

import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import { waitForAppReady } from "./simple-page.ts";

/**
 * The word presentation slide with a long translation list (uwuwu#920):
 * the seeded word is swapped to 地, whose dictionary entry carries eight
 * RU translations — the owner's screenshot symptom. The slide must render
 * them as one comma-joined flow (capped to seven by the domain), never as
 * a tall column of list items eating the card.
 *
 * The swap mirrors `swapSeededWordsToLong` in lesson-acquaintance-word.ts
 * but rewrites only the first seeded card, leaving that scenario's frames
 * (and task #921's audio-button matrix) untouched.
 */
export const lessonAcquaintanceLongTranslationsScenario: ShotScenario = {
  ...descriptors["lesson-acquaintance-long-translations"],
  async run({ page }, sink) {
    await swapFirstSeededWordToChi(page);

    await page.goto("/lesson");
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await waitForAppReady(page);

    const hand = page.getByTestId("acquaintance-view");
    await hand.waitFor({ state: "visible", timeout: 180_000 });

    // Presentation walk: the whole hand is presented card by card, so the
    // swapped word slide is guaranteed to appear before training.
    const next = page.getByTestId("acquaintance-next-btn");
    let shot = false;
    for (let index = 0; index < 12 && !shot; index++) {
      const wordSlide = page.getByTestId("acquaintance-word-slide");
      if (await wordSlide.isVisible().catch(() => false)) {
        const translations = page.getByTestId("acquaintance-translations");
        // Another seeded word slide may come first in the hand: only the
        // swapped word (地, eight RU senses) proves the long-list flow.
        const isLongWord = await translations
          .textContent()
          .then((text) => text?.includes("земля, почва, суша") ?? false)
          .catch(() => false);
        if (isLongWord) {
          // Flow evidence before the frame: no list items, and the first
          // dictionary senses of 地 joined into one comma-joined text.
          await expect(translations.locator("li")).toHaveCount(0);
          await expect(translations).toContainText("земля, почва, суша");
          // Cap W-9 pin (uwuwu#920): the slide receives the dictionary list
          // routed through the domain constructor, so exactly the first
          // seven senses reach the card — the eighth (база) must not
          // appear here (it stays visible only on the uncapped word
          // detail page).
          await expect(translations).toHaveText(
            "земля, почва, суша, материк, место, локация, основание",
          );
          await waitForFontsReady(page);
          await sink.shot("word-presentation-long", {
            marker: "acquaintance-word-slide",
          });
          shot = true;
          break;
        }
      }
      await next.click({ timeout: 2_000 }).catch(() => undefined);
      // State wait: the slide advanced (bounded walk, same pattern as the
      // kanji presentation scenario).
      await page.waitForTimeout(500);
    }
    expect(shot, "the hand must show the long-translations word slide").toBe(
      true,
    );
  },
};

/** The seeded word card the long-translation swap rewrites (see the preset). */
const FIRST_SEEDED_WORD_CARD = "01JCAX86C980JDZAC4AHN7CP1Y";
/** The owner's screenshot word: eight RU translations in the dictionary. */
const LONG_TRANSLATION_WORD = "地";

/**
 * Swap the first seeded word card to 地 in the same IndexedDB record the
 * acquaintance-hand preset seeds — before the lesson builds its hand.
 */
async function swapFirstSeededWordToChi(page: Page): Promise<void> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: {
      study_cards?: Record<
        string,
        { card?: Record<string, { word?: { text: string } }> }
      >;
    };
  };
  const vocabulary =
    user.knowledge_set?.study_cards?.[FIRST_SEEDED_WORD_CARD]?.card?.[
      "Vocabulary"
    ];
  if (!vocabulary?.word) {
    throw new Error(
      `seeded word card ${FIRST_SEEDED_WORD_CARD} is missing — the acquaintance-hand preset changed its ids`,
    );
  }
  vocabulary.word.text = LONG_TRANSLATION_WORD;
  await writeStoredUser(page, stored.key, JSON.stringify(user));
}
