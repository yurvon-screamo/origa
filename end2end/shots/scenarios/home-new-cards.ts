import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";
import { readStoredUser, seedDueCards, writeStoredUser } from "../seed.ts";

/** The number of due cards the seeded state produces. */
const DUE_TARGET = 37;

/** Lessons the seeded debt of DUE_TARGET cards puts before new cards. */
const SEEDED_LESSONS = 1;

interface SeedCard {
  card?: Record<string, unknown>;
  memory_history?: {
    current_state?: Record<string, unknown> | null;
    last_review_date?: string | null;
  } | null;
  card_id?: string;
  is_favorite?: boolean;
  perfect_streak_since_known?: number;
  favorite_changed_at?: string | null;
}

/** A valid ULID base; the last character varies over `0..=7`. */
const NEW_CARD_ID_BASE = "01JCBZ8QK0AX4W7YH2Z5P9T3G";

const NEW_CARD_WORDS = ["ヰ", "ヱ", "ヵ", "ヶ", "ヮ", "ヰヱ", "ヵヶ"];

/**
 * Injects new vocabulary cards under ids the server copy
 * has never seen: the mount sync merges the server snapshot over the
 * local record, and a local card turned new by hand loses its `None`
 * review state to the server's — an unknown id survives the merge.
 */
function seedNewCards(userJson: string): string {
  const user = JSON.parse(userJson) as {
    knowledge_set?: { study_cards?: Record<string, SeedCard> };
  };
  const cards = ((user.knowledge_set ??= {}).study_cards ??= {});
  NEW_CARD_WORDS.forEach((text, index) => {
    const card_id = `${NEW_CARD_ID_BASE.slice(0, 25)}${index}`;
    cards[card_id] = {
      card_id,
      card: { Vocabulary: { word: { text }, reverse_side: null, pos: null } },
      memory_history: { current_state: null },
      is_favorite: false,
      perfect_streak_since_known: 0,
      favorite_changed_at: null,
    };
  });
  return JSON.stringify(user);
}

/**
 * Parks every reviewed card's next review date 30 days out (and bumps
 * `last_review_date` so the local seed wins the mount-sync LWW merge):
 * the day-one state a fresh profile lands in drifts over time as the
 * preset's reviewed cards come due, burying the new-card horizon
 * under debt (master fail: «102 урока» instead of the next lesson).
 */
function clearDueDebt(userJson: string): string {
  const user = JSON.parse(userJson) as {
    knowledge_set?: { study_cards?: Record<string, SeedCard> };
  };
  const future = new Date(Date.now() + 30 * 86_400_000).toISOString();
  const nowStamp = new Date().toISOString();
  for (const card of Object.values(user.knowledge_set?.study_cards ?? {})) {
    const memory = card.memory_history;
    if (!memory?.current_state) continue;
    memory.current_state.next_review_date = future;
    memory.last_review_date = nowStamp;
  }
  return JSON.stringify(user);
}

/**
 * `seedDueCards` makes cards overdue whatever their stability. The hand
 * debt counts only cards still in progress, so the seeded overdue cards
 * get a stability under the known threshold.
 */
function makeOverdueInProgress(userJson: string): string {
  const user = JSON.parse(userJson) as {
    knowledge_set?: { study_cards?: Record<string, SeedCard> };
  };
  const now = Date.now();
  for (const card of Object.values(user.knowledge_set?.study_cards ?? {})) {
    const state = card.memory_history?.current_state as
      | { next_review_date?: string; stability?: { value?: number } }
      | null
      | undefined;
    if (!state?.next_review_date) continue;
    if (new Date(state.next_review_date).getTime() > now) continue;
    if (state.stability) state.stability.value = 10;
  }
  return JSON.stringify(user);
}

/**
 * The new-cards line in the header of the day overview (uwuwu#2995).
 *
 * Two states are captured: the day-one state a fresh profile really lands
 * in (the whole imported corpus is past its review date) and a seeded
 * state with an exact number of due cards.
 */
export const homeNewCardsScenario: ShotScenario = {
  ...descriptors["home-new-cards"],
  async run({ page }, sink) {
    const stored = await readStoredUser(page);

    // The `onboarded` preset has every card reviewed, so nothing is
    // new: the line is hidden and the olive «Всё изучено» label speaks.
    await expect(page.getByTestId("home-today-overview")).toContainText(
      "Всё изучено",
      { timeout: 120_000 },
    );

    // State one: new cards and no debt — the hand opens next lesson.
    await writeStoredUser(
      page,
      stored.key,
      clearDueDebt(seedNewCards(stored.value)),
    );
    await page.reload({ waitUntil: "domcontentloaded" });
    const line = page.getByTestId("home-today-overview-new-cards");
    await expect(line).toHaveText("Новые карты в следующем уроке", {
      timeout: 120_000,
    });
    await page.waitForTimeout(1_500);
    await waitForSyncToastToDisappear(page);
    await sink.shot("new-cards-next-lesson", {
      marker: "home-today-overview",
    });

    // State two: the same new cards behind a deep due queue.
    const seeded = seedDueCards(
      seedNewCards(stored.value),
      new Date(),
      DUE_TARGET,
    );
    seeded.json = makeOverdueInProgress(seeded.json);
    expect(
      seeded.due,
      "the seed must produce exactly DUE_TARGET due cards",
    ).toBe(DUE_TARGET);
    await writeStoredUser(page, stored.key, seeded.json);

    // The reload re-reads the local record. The mount sync merges the
    // server snapshot with max()/LWW semantics — the seeded future
    // dates survive because every patched card carries a bumped
    // `last_review_date`.
    await page.reload({ waitUntil: "domcontentloaded" });
    await expect(line).toBeVisible({ timeout: 120_000 });
    await expect(line).toHaveText(new RegExp(`\\b${SEEDED_LESSONS}\\b`), {
      timeout: 120_000,
    });
    await page.waitForTimeout(1_500);
    await sink.shot("new-cards-deep-debt", {
      marker: "home-today-overview",
    });
  },
};
