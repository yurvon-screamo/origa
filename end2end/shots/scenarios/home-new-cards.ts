import { expect } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";
import { readStoredUser, seedDueCards, writeStoredUser } from "../seed.ts";

/** The number of due cards the seeded state produces. */
const DUE_TARGET = 37;

/** Lessons the seeded debt of DUE_TARGET cards puts before new cards. */
const SEEDED_LESSONS = 1;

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

    const line = page.getByTestId("home-today-overview-new-cards");
    await expect(line).toBeVisible({ timeout: 120_000 });
    // Day-one oracle (uwuwu#2864): only the presence of a lesson
    // estimate is asserted here — its exact value is the product's own
    // predicate over the imported corpus, already pinned by the
    // domain tests. The exact-number oracle is the seeded phase
    // below, where the product renders the seeded state back.
    await expect(line).toHaveText(/\b\d+\b/, { timeout: 120_000 });
    await page.waitForTimeout(1_500);
    await waitForSyncToastToDisappear(page);
    await sink.shot("new-cards-day-one", {
      marker: "home-today-overview-new-cards",
    });

    const seeded = seedDueCards(stored.value, new Date(), DUE_TARGET);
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
      marker: "home-today-overview-new-cards",
    });
  },
};
