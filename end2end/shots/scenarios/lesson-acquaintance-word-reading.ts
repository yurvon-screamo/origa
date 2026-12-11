import { expect, type Page } from "@playwright/test";

import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../catalog.ts";
import type { ShotScenario } from "../scenario.ts";
import { readStoredUser, writeStoredUser } from "../seed.ts";
import type { ShotSink } from "../types.ts";
import { waitForAppReady } from "./simple-page.ts";

/**
 * uwuwu#1982 screen oracle: the acquaintance word slide for 敵, where the
 * question side used to teach かたき while the example read てき. The
 * first seeded word card is swapped to 敵 before the lesson builds its
 * hand (the same stored-user mechanism `lesson-acquaintance-word` uses
 * for its long words); the content gate below — not the screen marker —
 * is the proof: the question ruby must be テキ and the example ruby over
 * 敵 must still be テキ.
 */

/** The first seeded word card of the acquaintance-hand preset. */
const FIRST_SEEDED_WORD_CARD = "01JCAX86C980JDZAC4AHN7CP1Y";
const TARGET_WORD = "敵";

/** Swap the first seeded word to 敵, in the same IndexedDB record the
 * acquaintance-hand preset seeds — before the lesson builds its hand. */
async function swapFirstSeededWordToTeki(page: Page): Promise<void> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: {
      study_cards?: Record<
        string,
        { card?: Record<string, { word?: { text: string } }> }
      >;
    };
  };
  const cards = user.knowledge_set?.study_cards ?? {};
  const vocabulary = cards[FIRST_SEEDED_WORD_CARD]?.card?.["Vocabulary"];
  if (!vocabulary?.word) {
    throw new Error(
      `seeded word card ${FIRST_SEEDED_WORD_CARD} is missing — the acquaintance-hand preset changed its ids`,
    );
  }
  vocabulary.word.text = TARGET_WORD;
  await writeStoredUser(page, stored.key, JSON.stringify(user));
}

/**
 * One step of a card walk: wait until the slide's `data-card-id` changes.
 * Waiting for the eventual target instead would burn the whole ceiling on
 * intermediate slides, where that target legitimately does not exist yet.
 */
async function waitForStepChange(
  page: Page,
  previousCardId: string | null,
): Promise<void> {
  await page
    .waitForFunction(
      (before: string | null) =>
        document
          .querySelector('[data-testid="acquaintance-slide"]')
          ?.getAttribute("data-card-id") !== before,
      previousCardId,
      { timeout: 1_000 },
    )
    .catch(() => undefined);
}

export const lessonAcquaintanceWordReadingScenario: ShotScenario = {
  ...descriptors["lesson-acquaintance-word-reading"],
  async run({ page }, sink) {
    await swapFirstSeededWordToTeki(page);

    await page.goto("/lesson");
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await waitForAppReady(page);

    const hand = page.getByTestId("acquaintance-view");
    await hand.waitFor({ state: "visible", timeout: 180_000 });

    // Walk to the word slide of the swapped card. A later word slide
    // (the second, unswapped seeded word) does not carry 敵 — advance
    // past it instead of gating on the wrong card.
    const next = page.getByTestId("acquaintance-next-btn");
    let presentationShot = false;
    for (let index = 0; index < 12 && !presentationShot; index++) {
      const slide = page.getByTestId("acquaintance-word-slide");
      const wordSlideVisible = await slide
        .isVisible()
        .catch(() => false);
      if (wordSlideVisible) {
        const slideText = await slide.innerText().catch(() => "");
        if (slideText.includes(TARGET_WORD)) {
          // Content gate (raw ruby/rt selectors by sanction: the slide's
          // ruby nodes carry no data-testid of their own — the first rt
          // is the question-side word reading, and a ruby whose text
          // contains 敵 with rt テキ is the example's f-pair over 敵).
          await expect(
            slide.locator("rt.furigana-rt").first(),
            "question side of 敵 must teach テキ",
          ).toHaveText("テキ", { timeout: 30_000 });
          // Scoped to the example line: an unscoped ruby filter would
          // also match the question-side ruby itself. The example mounts
          // async (load_word_examples), so this assert is the wait.
          const exampleLine = page.getByTestId("lesson-word-example");
          await expect(
            exampleLine,
            "the example line must mount for 敵",
          ).toBeVisible({ timeout: 30_000 });
          const exampleRuby = exampleLine
            .locator("ruby")
            .filter({ hasText: TARGET_WORD })
            .filter({ hasText: "テキ" });
          await expect(
            exampleRuby.first(),
            "example ruby over 敵 must read テキ",
          ).toBeVisible({ timeout: 30_000 });
          await waitForFontsReady(page);
          await sink.shot("word-presentation", {
            marker: "acquaintance-word-slide",
          });
          presentationShot = true;
          break;
        }
      }
      const cardIdBefore = await page
        .getByTestId("acquaintance-slide")
        .getAttribute("data-card-id", { timeout: 500 })
        .catch(() => null);
      await next.click({ timeout: 2_000 }).catch(() => undefined);
      await waitForStepChange(page, cardIdBefore);
    }
    expect(
      presentationShot,
      "the 敵 word presentation slide with matching readings",
    ).toBe(true);
  },
};
